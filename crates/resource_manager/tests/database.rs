use std::{fs, path::Path};

use resource_manager::{Error, ResourceManager};
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};

fn write_bms(path: &Path, title: &str) {
    fs::write(
        path,
        format!("#TITLE {title}\n#ARTIST Artist\n#GENRE Test\n#BPM 120\n"),
    )
    .unwrap();
}

#[tokio::test]
async fn scans_recursively_updates_removes_and_persists_per_root() {
    let temp = tempfile::tempdir().unwrap();
    let first = temp.path().join("first");
    let nested = first.join("nested");
    let second = temp.path().join("second");
    fs::create_dir_all(&nested).unwrap();
    fs::create_dir(&second).unwrap();
    let chart = nested.join("song.BME");
    let removed = first.join("removed.bms");
    let other = second.join("other.pms");
    write_bms(&chart, "Original");
    write_bms(&removed, "Removed");
    write_bms(&other, "Other");
    fs::write(first.join("ignored.txt"), "not a chart").unwrap();

    let database = temp.path().join("songs.sqlite");
    let manager = ResourceManager::open(&database).await.unwrap();
    let report = manager.scan_directory(&first).await.unwrap();
    assert_eq!(report.registered, 2);
    assert_eq!(report.removed, 0);
    assert!(report.traversal_complete);
    assert!(report.errors.is_empty());
    manager.scan_directory(&second).await.unwrap();

    write_bms(&chart, "Updated");
    fs::remove_file(removed).unwrap();
    let report = manager.scan_directory(&first).await.unwrap();
    assert_eq!(report.registered, 1);
    assert_eq!(report.removed, 1);

    drop(manager);
    let manager = ResourceManager::open(&database).await.unwrap();
    let songs = manager.songs().await.unwrap();
    assert_eq!(songs.len(), 2);
    let updated = songs
        .iter()
        .find(|song| song.title.as_deref() == Some("Updated"))
        .unwrap();
    assert_eq!(updated.artist.as_deref(), Some("Artist"));
    assert_eq!(updated.genre.as_deref(), Some("Test"));
    assert_eq!(updated.path, fs::canonicalize(chart).unwrap());
    assert!(
        songs
            .iter()
            .any(|song| song.title.as_deref() == Some("Other"))
    );
}

#[tokio::test]
async fn retains_unreadable_chart_and_reports_error_while_processing_others() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("charts");
    fs::create_dir(&root).unwrap();
    let broken = root.join("broken.bms");
    write_bms(&broken, "Previous");
    let manager = ResourceManager::open(temp.path().join("songs.sqlite"))
        .await
        .unwrap();
    manager.scan_directory(&root).await.unwrap();

    fs::write(&broken, [0xff]).unwrap();
    write_bms(&root.join("valid.bms"), "Valid");
    let report = manager.scan_directory(&root).await.unwrap();
    assert_eq!(report.registered, 1);
    assert_eq!(report.errors.len(), 1);
    assert_eq!(report.removed, 0);
    assert!(report.traversal_complete);
    let songs = manager.songs().await.unwrap();
    assert!(
        songs
            .iter()
            .any(|song| song.title.as_deref() == Some("Previous"))
    );
    assert!(
        songs
            .iter()
            .any(|song| song.title.as_deref() == Some("Valid"))
    );
}

#[tokio::test]
async fn incomplete_traversal_does_not_remove_existing_records() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("charts");
    fs::create_dir(&root).unwrap();
    write_bms(&root.join("song.bms"), "Previous");
    let manager = ResourceManager::open(temp.path().join("songs.sqlite"))
        .await
        .unwrap();
    manager.scan_directory(&root).await.unwrap();

    fs::remove_file(root.join("song.bms")).unwrap();
    fs::remove_dir(&root).unwrap();
    fs::write(&root, "not a directory").unwrap();
    let report = manager.scan_directory(&root).await.unwrap();
    assert!(!report.traversal_complete);
    assert_eq!(report.errors.len(), 1);
    assert_eq!(report.removed, 0);
    assert_eq!(manager.songs().await.unwrap().len(), 1);
}

#[tokio::test]
async fn rejects_newer_database_versions() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("songs.sqlite");
    let options = SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true);
    let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
    sqlx::query("PRAGMA user_version = 999")
        .execute(&mut connection)
        .await
        .unwrap();
    connection.close().await.unwrap();

    assert!(matches!(
        ResourceManager::open(&path).await,
        Err(Error::UnsupportedSchema(999))
    ));
}
