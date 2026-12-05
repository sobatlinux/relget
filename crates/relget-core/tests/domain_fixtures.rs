use relget_core::domain::Release;

#[test]
fn deserializes_a_sample_release_fixture() {
    let json = include_str!("fixtures/release.json");
    let release: Release = serde_json::from_str(json).expect("fixture must deserialize");

    assert_eq!(release.tag, "v1.2.3");
    assert_eq!(release.version(), "1.2.3");
    assert!(release.is_selectable());
    assert!(!release.prerelease);
    assert_eq!(release.assets.len(), 2);

    let first = &release.assets[0];
    assert_eq!(first.name, "foo-1.2.3-1.x86_64.rpm");
    assert_eq!(first.size, 123456);
    assert_eq!(first.digest.as_deref(), Some("sha256:deadbeef"));

    let second = &release.assets[1];
    assert_eq!(second.digest, None);
}

#[test]
fn drafts_are_not_selectable() {
    let release = Release {
        tag: "v2.0.0".into(),
        name: None,
        published_at: None,
        draft: true,
        prerelease: false,
        assets: Vec::new(),
    };

    assert!(!release.is_selectable());
}
