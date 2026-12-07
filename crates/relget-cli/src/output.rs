use std::io::{self, IsTerminal};

use relget_core::version::UpdateStatus;
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Copy)]
pub enum Style {
    Bold,
    Green,
    Yellow,
    Dim,
}

impl Style {
    fn prefix(self) -> &'static str {
        match self {
            Self::Bold => "\x1b[1m",
            Self::Green => "\x1b[32m",
            Self::Yellow => "\x1b[33m",
            Self::Dim => "\x1b[2m",
        }
    }
}

pub struct Cell {
    text: String,
    style: Option<Style>,
}

impl Cell {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: None,
        }
    }

    pub fn styled(text: impl Into<String>, style: Style) -> Self {
        Self {
            text: text.into(),
            style: Some(style),
        }
    }

    fn width(&self) -> usize {
        self.text.width()
    }

    fn render(&self, width: usize, color: bool) -> String {
        let padding = " ".repeat(width.saturating_sub(self.width()));
        match (color, self.style) {
            (true, Some(style)) => {
                format!("{}{}{}{}", style.prefix(), self.text, "\x1b[0m", padding)
            }
            _ => format!("{}{}", self.text, padding),
        }
    }
}

pub struct Table {
    headers: Vec<Cell>,
    rows: Vec<Vec<Cell>>,
}

impl Table {
    pub fn new(headers: &[&str]) -> Self {
        Self {
            headers: headers
                .iter()
                .map(|header| Cell::styled(header.to_uppercase(), Style::Bold))
                .collect(),
            rows: Vec::new(),
        }
    }

    pub fn row(&mut self, cells: Vec<Cell>) {
        debug_assert_eq!(cells.len(), self.headers.len());
        self.rows.push(cells);
    }

    pub fn render(&self, color: bool) -> String {
        let columns = self.headers.len();
        let mut widths: Vec<usize> = self.headers.iter().map(Cell::width).collect();
        for row in &self.rows {
            for (index, cell) in row.iter().enumerate() {
                widths[index] = widths[index].max(cell.width());
            }
        }

        let mut out = String::new();
        out.push_str(&render_row(&self.headers, &widths, columns, color));
        out.push('\n');
        for row in &self.rows {
            out.push_str(&render_row(row, &widths, columns, color));
            out.push('\n');
        }
        out
    }
}

fn render_row(cells: &[Cell], widths: &[usize], columns: usize, color: bool) -> String {
    let mut line = String::new();
    for (index, cell) in cells.iter().enumerate() {
        line.push_str(&cell.render(widths[index], color));
        if index + 1 < columns {
            line.push_str("  ");
        }
    }
    line.trim_end().to_owned()
}

pub struct Fields {
    rows: Vec<(String, Cell)>,
}

impl Fields {
    pub fn new() -> Self {
        Self { rows: Vec::new() }
    }

    pub fn field(&mut self, label: &str, value: impl Into<String>) {
        self.rows.push((label.to_owned(), Cell::new(value)));
    }

    pub fn styled(&mut self, label: &str, value: impl Into<String>, style: Style) {
        self.rows
            .push((label.to_owned(), Cell::styled(value, style)));
    }

    pub fn render(&self, color: bool) -> String {
        let width = self
            .rows
            .iter()
            .map(|(label, _)| label.width())
            .max()
            .unwrap_or(0);
        let mut out = String::new();
        for (label, cell) in &self.rows {
            out.push_str(label);
            out.push_str(&" ".repeat(width.saturating_sub(label.width()) + 2));
            out.push_str(&cell.render(cell.width(), color));
            out.push('\n');
        }
        out
    }
}

pub fn color_enabled() -> bool {
    io::stdout().is_terminal()
        && std::env::var_os("NO_COLOR").is_none()
        && std::env::var("TERM")
            .map(|term| term != "dumb")
            .unwrap_or(true)
}

pub fn status_style(status: UpdateStatus) -> Style {
    match status {
        UpdateStatus::UpToDate => Style::Green,
        UpdateStatus::UpdateAvailable => Style::Yellow,
        UpdateStatus::NotInstalled | UpdateStatus::Unknown => Style::Dim,
    }
}

pub fn short_timestamp(value: Option<&str>) -> String {
    let Some(value) = value else {
        return "never".into();
    };

    let date = value.get(0..10);
    let separator = value.as_bytes().get(10).copied();
    let time = value.get(11..16);
    match (date, separator, time) {
        (Some(date), Some(b'T'), Some(time)) => format!("{date} {time}Z"),
        _ => value.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_align_columns_without_borders() {
        let mut table = Table::new(&["A", "LONG"]);
        table.row(vec![Cell::new("1"), Cell::new("x")]);
        table.row(vec![Cell::new("22"), Cell::new("yy")]);

        assert_eq!(table.render(false), "A   LONG\n1   x\n22  yy\n");
    }

    #[test]
    fn colored_cells_do_not_change_widths() {
        let mut table = Table::new(&["A", "STATUS"]);
        table.row(vec![
            Cell::new("1"),
            Cell::styled("up to date", Style::Green),
        ]);

        let rendered = table.render(true);
        assert!(rendered.contains("\x1b[1mA"));
        assert!(rendered.contains("\x1b[32mup to date\x1b[0m"));
        assert!(rendered.lines().all(|line| !line.ends_with(' ')));
    }

    #[test]
    fn fields_align_labels() {
        let mut fields = Fields::new();
        fields.field("Application", "owner/repo");
        fields.field("Transaction", "42");

        assert_eq!(
            fields.render(false),
            "Application  owner/repo\nTransaction  42\n"
        );
    }

    #[test]
    fn timestamps_are_shortened() {
        assert_eq!(
            short_timestamp(Some("2026-12-07T02:03:00.197877522Z")),
            "2026-12-07 02:03Z"
        );
        assert_eq!(short_timestamp(None), "never");
        assert_eq!(short_timestamp(Some("not a timestamp")), "not a timestamp");
    }

    #[test]
    fn unicode_width_is_used() {
        let mut table = Table::new(&["NAME"]);
        table.row(vec![Cell::new("日本")]);
        let rendered = table.render(false);
        assert!(rendered.contains("NAME"));
        assert!(rendered.contains("日本"));
    }
}
