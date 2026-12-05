use std::path::Path;

use rusqlite::{params, Connection};

use crate::domain::{Release, ReleaseStrategy, SelectionPolicy, SourceConfig, TrackedApp};
use crate::error::{RelgetError, Result};
use crate::util::now_rfc3339;

const SCHEMA_VERSION: i64 = 1;

const APP_COLUMNS: &str = "id, source_config, asset_override, prereleases, selection_strategy, \
     package_name, installed_evr, upstream_version, last_checked_at, etag";

const SCHEMA_V1: &str = r#"
CREATE TABLE IF NOT EXISTS apps (
    id                 TEXT PRIMARY KEY,
    source_kind        TEXT NOT NULL,
    source_config      TEXT NOT NULL,
    asset_override     TEXT,
    prereleases        INTEGER NOT NULL DEFAULT 0,
    selection_strategy TEXT NOT NULL DEFAULT 'newest_by_date',
    package_name       TEXT,
    installed_evr      TEXT,
    upstream_version   TEXT,
    last_checked_at    TEXT,
    etag               TEXT,
    created_at         TEXT NOT NULL,
    updated_at         TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS releases (
    app_id       TEXT NOT NULL REFERENCES apps(id) ON DELETE CASCADE,
    tag          TEXT NOT NULL,
    name         TEXT,
    published_at TEXT,
    draft        INTEGER NOT NULL DEFAULT 0,
    prerelease   INTEGER NOT NULL DEFAULT 0,
    assets_json  TEXT NOT NULL,
    fetched_at   TEXT NOT NULL,
    PRIMARY KEY (app_id, tag)
);

CREATE TABLE IF NOT EXISTS installs (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    app_id         TEXT NOT NULL REFERENCES apps(id) ON DELETE CASCADE,
    evr            TEXT NOT NULL,
    rpm_path       TEXT,
    transaction_id TEXT,
    sha256         TEXT,
    installed_at   TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_releases_app_published
    ON releases(app_id, published_at DESC);
CREATE INDEX IF NOT EXISTS idx_installs_app_installed
    ON installs(app_id, installed_at DESC);
"#;

/// The local SQLite state store.
pub struct State {
    conn: Connection,
}

impl State {
    /// Open (or create) the state database at `path`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Self::from_connection(Connection::open(path)?)
    }

    /// Open an in-memory database, mainly for tests.
    pub fn open_in_memory() -> Result<Self> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(conn: Connection) -> Result<Self> {
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
        let mut state = Self { conn };
        state.migrate()?;
        Ok(state)
    }

    fn migrate(&mut self) -> Result<()> {
        let version: i64 =
            self.conn
                .pragma_query_value(None, "user_version", |row| row.get(0))?;

        if version < 1 {
            self.conn.execute_batch(SCHEMA_V1)?;
            self.conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }

        Ok(())
    }

    pub fn schema_version(&self) -> Result<i64> {
        Ok(self
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))?)
    }

    pub fn app_count(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM apps", [], |row| row.get(0))?)
    }

    pub fn table_exists(&self, name: &str) -> Result<bool> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [name],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    // -- applications ------------------------------------------------------

    pub fn insert_app(&mut self, app: &TrackedApp) -> Result<()> {
        let source = serde_json::to_string(&app.source)?;
        let now = now_rfc3339();

        self.conn.execute(
            "INSERT INTO apps (
                id, source_kind, source_config, asset_override, prereleases,
                selection_strategy, package_name, installed_evr, upstream_version,
                last_checked_at, etag, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)",
            params![
                app.id,
                app.source.kind(),
                source,
                app.policy.asset_override.as_deref(),
                app.policy.prereleases as i64,
                strategy_name(app.policy.strategy),
                app.package_name.as_deref(),
                app.installed_evr.as_deref(),
                app.upstream_version.as_deref(),
                app.last_checked_at.as_deref(),
                app.etag.as_deref(),
                now,
            ],
        )?;

        Ok(())
    }

    pub fn get_app(&self, id: &str) -> Result<Option<TrackedApp>> {
        let sql = format!("SELECT {APP_COLUMNS} FROM apps WHERE id = ?1");
        let mut statement = self.conn.prepare(&sql)?;
        let mut rows = statement.query([id])?;

        match rows.next()? {
            Some(row) => Ok(Some(app_from_row(row)?)),
            None => Ok(None),
        }
    }

    pub fn find_app_by_source(&self, source: &SourceConfig) -> Result<Option<TrackedApp>> {
        let sql = format!(
            "SELECT {APP_COLUMNS} FROM apps WHERE source_kind = ?1 AND source_config = ?2"
        );
        let serialized = serde_json::to_string(source)?;
        let mut statement = self.conn.prepare(&sql)?;
        let mut rows = statement.query(params![source.kind(), serialized])?;

        match rows.next()? {
            Some(row) => Ok(Some(app_from_row(row)?)),
            None => Ok(None),
        }
    }

    pub fn list_apps(&self) -> Result<Vec<TrackedApp>> {
        let sql = format!("SELECT {APP_COLUMNS} FROM apps ORDER BY id");
        let mut statement = self.conn.prepare(&sql)?;
        let mut rows = statement.query([])?;
        let mut apps = Vec::new();

        while let Some(row) = rows.next()? {
            apps.push(app_from_row(row)?);
        }

        Ok(apps)
    }

    pub fn update_app(&mut self, app: &TrackedApp) -> Result<()> {
        let source = serde_json::to_string(&app.source)?;
        let now = now_rfc3339();

        self.conn.execute(
            "UPDATE apps SET
                source_kind = ?2, source_config = ?3, asset_override = ?4,
                prereleases = ?5, selection_strategy = ?6, package_name = ?7,
                installed_evr = ?8, upstream_version = ?9, last_checked_at = ?10,
                etag = ?11, updated_at = ?12
             WHERE id = ?1",
            params![
                app.id,
                app.source.kind(),
                source,
                app.policy.asset_override.as_deref(),
                app.policy.prereleases as i64,
                strategy_name(app.policy.strategy),
                app.package_name.as_deref(),
                app.installed_evr.as_deref(),
                app.upstream_version.as_deref(),
                app.last_checked_at.as_deref(),
                app.etag.as_deref(),
                now,
            ],
        )?;

        Ok(())
    }

    pub fn delete_app(&mut self, id: &str) -> Result<bool> {
        let removed = self.conn.execute("DELETE FROM apps WHERE id = ?1", [id])?;
        Ok(removed > 0)
    }

    pub fn set_installed(
        &mut self,
        id: &str,
        package_name: Option<&str>,
        installed_evr: Option<&str>,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE apps SET package_name = ?2, installed_evr = ?3, updated_at = ?4 WHERE id = ?1",
            params![id, package_name, installed_evr, now_rfc3339()],
        )?;
        Ok(())
    }

    pub fn touch_checked(&mut self, id: &str, checked_at: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE apps SET last_checked_at = ?2, updated_at = ?2 WHERE id = ?1",
            params![id, checked_at],
        )?;
        Ok(())
    }

    // -- release cache -----------------------------------------------------

    pub fn save_releases(
        &mut self,
        app_id: &str,
        releases: &[Release],
        etag: Option<&str>,
        fetched_at: &str,
        upstream_version: Option<&str>,
    ) -> Result<()> {
        let transaction = self.conn.transaction()?;
        transaction.execute("DELETE FROM releases WHERE app_id = ?1", [app_id])?;

        for release in releases {
            let assets = serde_json::to_string(&release.assets)?;
            transaction.execute(
                "INSERT INTO releases (
                    app_id, tag, name, published_at, draft, prerelease, assets_json, fetched_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    app_id,
                    release.tag,
                    release.name.as_deref(),
                    release.published_at.as_deref(),
                    release.draft as i64,
                    release.prerelease as i64,
                    assets,
                    fetched_at,
                ],
            )?;
        }

        transaction.execute(
            "UPDATE apps SET etag = ?2, last_checked_at = ?3, upstream_version = ?4, updated_at = ?3
             WHERE id = ?1",
            params![app_id, etag, fetched_at, upstream_version],
        )?;

        transaction.commit()?;
        Ok(())
    }

    pub fn load_releases(&self, app_id: &str) -> Result<Vec<Release>> {
        let mut statement = self.conn.prepare(
            "SELECT tag, name, published_at, draft, prerelease, assets_json
             FROM releases WHERE app_id = ?1 ORDER BY published_at DESC, tag DESC",
        )?;
        let mut rows = statement.query([app_id])?;
        let mut releases = Vec::new();

        while let Some(row) = rows.next()? {
            let assets: String = row.get(5)?;
            releases.push(Release {
                tag: row.get(0)?,
                name: row.get(1)?,
                published_at: row.get(2)?,
                draft: row.get::<_, i64>(3)? != 0,
                prerelease: row.get::<_, i64>(4)? != 0,
                assets: serde_json::from_str(&assets)?,
            });
        }

        Ok(releases)
    }

    // -- installations -----------------------------------------------------

    pub fn record_install(
        &mut self,
        app_id: &str,
        package_name: &str,
        evr: &str,
        rpm_path: Option<&str>,
        transaction_id: Option<&str>,
        sha256: &str,
        installed_at: &str,
    ) -> Result<()> {
        let transaction = self.conn.transaction()?;

        transaction.execute(
            "INSERT INTO installs (app_id, evr, rpm_path, transaction_id, sha256, installed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![app_id, evr, rpm_path, transaction_id, sha256, installed_at],
        )?;

        transaction.execute(
            "UPDATE apps SET package_name = ?2, installed_evr = ?3, updated_at = ?4 WHERE id = ?1",
            params![app_id, package_name, evr, installed_at],
        )?;

        transaction.commit()?;
        Ok(())
    }

    pub fn previous_sha256(&self, app_id: &str, evr: &str) -> Result<Option<String>> {
        let mut statement = self.conn.prepare(
            "SELECT sha256 FROM installs WHERE app_id = ?1 AND evr = ?2
             ORDER BY installed_at DESC, id DESC LIMIT 1",
        )?;
        let mut rows = statement.query(params![app_id, evr])?;

        match rows.next()? {
            Some(row) => Ok(row.get(0)?),
            None => Ok(None),
        }
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    pub fn connection_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }
}

fn strategy_name(strategy: ReleaseStrategy) -> &'static str {
    match strategy {
        ReleaseStrategy::NewestByDate => "newest_by_date",
    }
}

fn strategy_from_name(value: &str) -> Result<ReleaseStrategy> {
    match value {
        "newest_by_date" => Ok(ReleaseStrategy::NewestByDate),
        other => Err(RelgetError::State(format!(
            "unknown release selection strategy `{other}`"
        ))),
    }
}

fn app_from_row(row: &rusqlite::Row<'_>) -> Result<TrackedApp> {
    let id: String = row.get(0)?;
    let source: String = row.get(1)?;
    let source: SourceConfig = serde_json::from_str(&source)?;
    let asset_override: Option<String> = row.get(2)?;
    let prereleases: i64 = row.get(3)?;
    let strategy: String = row.get(4)?;

    Ok(TrackedApp {
        id,
        source,
        policy: SelectionPolicy {
            prereleases: prereleases != 0,
            asset_override,
            strategy: strategy_from_name(&strategy)?,
        },
        package_name: row.get(5)?,
        installed_evr: row.get(6)?,
        upstream_version: row.get(7)?,
        last_checked_at: row.get(8)?,
        etag: row.get(9)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Asset;

    fn app() -> TrackedApp {
        TrackedApp {
            id: "github:owner/repo".into(),
            source: SourceConfig::github("owner", "repo"),
            policy: SelectionPolicy::default(),
            package_name: None,
            installed_evr: None,
            upstream_version: None,
            last_checked_at: None,
            etag: None,
        }
    }

    fn release(tag: &str) -> Release {
        Release {
            tag: tag.into(),
            name: Some(tag.into()),
            published_at: Some("2026-01-01T00:00:00Z".into()),
            draft: false,
            prerelease: false,
            assets: vec![Asset {
                name: format!("tool-{tag}-1.x86_64.rpm"),
                url: "https://example.com/tool.rpm".into(),
                size: 1,
                digest: None,
            }],
        }
    }

    #[test]
    fn fresh_database_initializes_and_reopens() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("relget.db");

        {
            let state = State::open(&path).unwrap();
            assert_eq!(state.schema_version().unwrap(), 1);
            assert_eq!(state.app_count().unwrap(), 0);
            for table in ["apps", "releases", "installs"] {
                assert!(state.table_exists(table).unwrap(), "missing {table}");
            }
        }

        let state = State::open(&path).unwrap();
        assert_eq!(state.schema_version().unwrap(), 1);
        assert_eq!(state.app_count().unwrap(), 0);
    }

    #[test]
    fn migration_is_idempotent() {
        let state = State::open_in_memory().unwrap();
        assert_eq!(state.schema_version().unwrap(), SCHEMA_VERSION);
        drop(state);

        let state = State::open_in_memory().unwrap();
        assert_eq!(state.schema_version().unwrap(), SCHEMA_VERSION);
    }

    #[test]
    fn inserts_lists_and_deletes_apps() {
        let mut state = State::open_in_memory().unwrap();
        let app = app();

        state.insert_app(&app).unwrap();
        assert_eq!(state.list_apps().unwrap(), vec![app.clone()]);
        assert_eq!(state.get_app(&app.id).unwrap(), Some(app.clone()));
        assert!(state.delete_app(&app.id).unwrap());
        assert!(state.list_apps().unwrap().is_empty());
        assert!(!state.delete_app(&app.id).unwrap());
    }

    #[test]
    fn rejects_duplicate_apps() {
        let mut state = State::open_in_memory().unwrap();
        state.insert_app(&app()).unwrap();

        assert!(state.insert_app(&app()).is_err());
    }

    #[test]
    fn finds_an_app_by_source() {
        let mut state = State::open_in_memory().unwrap();
        state.insert_app(&app()).unwrap();

        let found = state
            .find_app_by_source(&SourceConfig::github("owner", "repo"))
            .unwrap();
        assert_eq!(found.map(|app| app.id), Some("github:owner/repo".into()));

        assert!(state
            .find_app_by_source(&SourceConfig::github("other", "repo"))
            .unwrap()
            .is_none());
    }

    #[test]
    fn persists_selection_policy() {
        let mut state = State::open_in_memory().unwrap();
        let mut app = app();
        app.policy.prereleases = true;
        app.policy.asset_override = Some("x86_64".into());
        state.insert_app(&app).unwrap();

        let loaded = state.get_app(&app.id).unwrap().unwrap();
        assert!(loaded.policy.prereleases);
        assert_eq!(loaded.policy.asset_override.as_deref(), Some("x86_64"));
    }

    #[test]
    fn saves_and_loads_releases_and_updates_check_metadata() {
        let mut state = State::open_in_memory().unwrap();
        state.insert_app(&app()).unwrap();

        state
            .save_releases(
                "github:owner/repo",
                &[release("v2.0.0"), release("v1.0.0")],
                Some("\"etag\""),
                "2026-02-01T00:00:00Z",
                Some("2.0.0"),
            )
            .unwrap();

        let loaded = state.load_releases("github:owner/repo").unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].tag, "v2.0.0");
        assert_eq!(loaded[0].assets.len(), 1);

        let app = state.get_app("github:owner/repo").unwrap().unwrap();
        assert_eq!(app.etag.as_deref(), Some("\"etag\""));
        assert_eq!(app.upstream_version.as_deref(), Some("2.0.0"));
        assert_eq!(app.last_checked_at.as_deref(), Some("2026-02-01T00:00:00Z"));
    }

    #[test]
    fn records_installs_and_previous_digests() {
        let mut state = State::open_in_memory().unwrap();
        state.insert_app(&app()).unwrap();

        state
            .record_install(
                "github:owner/repo",
                "tool",
                "2.0.0-1",
                Some("/tmp/tool.rpm"),
                Some("42"),
                "abc",
                "2026-03-01T00:00:00Z",
            )
            .unwrap();

        let app = state.get_app("github:owner/repo").unwrap().unwrap();
        assert_eq!(app.package_name.as_deref(), Some("tool"));
        assert_eq!(app.installed_evr.as_deref(), Some("2.0.0-1"));
        assert_eq!(
            state.previous_sha256("github:owner/repo", "2.0.0-1").unwrap(),
            Some("abc".into())
        );
        assert_eq!(
            state.previous_sha256("github:owner/repo", "9.9.9-1").unwrap(),
            None
        );
    }
}
