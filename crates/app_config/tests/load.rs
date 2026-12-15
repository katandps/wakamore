use std::{fs, path::PathBuf};

use app_config::{Config, Error};

#[test]
fn loads_multiple_search_roots_without_rebasing_relative_paths() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(
        &path,
        "song_search_roots = ['songs', '../more songs', 'D:\\BMS']\n",
    )
    .unwrap();

    let config = Config::load(path).unwrap();
    assert_eq!(
        config.song_search_roots,
        vec![
            PathBuf::from("songs"),
            PathBuf::from("../more songs"),
            PathBuf::from(r"D:\BMS")
        ]
    );
}

#[test]
fn missing_file_has_no_search_roots() {
    let temp = tempfile::tempdir().unwrap();
    let config = Config::load(temp.path().join("missing.toml")).unwrap();
    assert!(config.song_search_roots.is_empty());
}

#[test]
fn rejects_invalid_configuration() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    for source in [
        "song_search_roots = [",
        "song_search_roots = 'songs'",
        "other = []",
    ] {
        fs::write(&path, source).unwrap();
        assert!(matches!(Config::load(&path), Err(Error::Parse { .. })));
    }
    fs::write(&path, "song_search_roots = ['songs', '']").unwrap();
    assert!(matches!(
        Config::load(&path),
        Err(Error::EmptyRoot { index: 1, .. })
    ));
}

#[test]
fn reports_read_errors_other_than_missing_file() {
    let temp = tempfile::tempdir().unwrap();
    assert!(matches!(Config::load(temp.path()), Err(Error::Read { .. })));
}

#[test]
fn adds_root_without_losing_other_settings_or_duplicating_it() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let root = temp.path().join("songs");
    fs::create_dir(&root).unwrap();
    fs::write(
        &path,
        "# keep this\nsong_search_roots = []\nother = 'value'\n",
    )
    .unwrap();

    let (config, added) = Config::add_song_search_root(&path, &root).unwrap();
    assert!(added);
    assert_eq!(config.song_search_roots, vec![root.clone()]);
    assert_eq!(Config::load(&path).unwrap(), config);
    let content = fs::read_to_string(&path).unwrap();
    assert!(content.contains("# keep this"));
    assert!(content.contains("other = 'value'"));
    assert!(!Config::add_song_search_root(&path, &root).unwrap().1);
}

#[test]
fn adding_root_creates_missing_file_and_does_not_replace_invalid_file() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let root = temp.path().join("songs");
    fs::create_dir(&root).unwrap();
    assert!(Config::add_song_search_root(&path, &root).unwrap().1);
    assert_eq!(
        Config::load(&path).unwrap().song_search_roots,
        vec![root.clone()]
    );

    fs::write(&path, "invalid = [").unwrap();
    assert!(matches!(
        Config::add_song_search_root(&path, &root),
        Err(Error::Parse { .. })
    ));
    assert_eq!(fs::read_to_string(path).unwrap(), "invalid = [");
}
