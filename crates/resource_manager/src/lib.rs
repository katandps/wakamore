mod schema;

use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

use play_chart::{PlayChartMetaData, PlayChartWarnings};
use sqlx::{
    Row, SqlitePool,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use tokio::sync::Mutex;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("filesystem error: {0}")]
    Io(#[from] io::Error),
    #[error("background scan failed: {0}")]
    Task(#[from] tokio::task::JoinError),
    #[error("unsupported database schema version: {0}")]
    UnsupportedSchema(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    pub root: PathBuf,
    pub path: PathBuf,
    pub title: Option<String>,
    pub sub_title: Option<String>,
    pub artist: Option<String>,
    pub sub_artist: Option<String>,
    pub genre: Option<String>,
}

#[derive(Debug)]
pub struct ScanIssue {
    pub path: PathBuf,
    pub message: String,
}

#[derive(Debug, Default)]
pub struct ScanReport {
    pub registered: usize,
    pub removed: u64,
    pub errors: Vec<ScanIssue>,
    pub warnings: Vec<ScanIssue>,
    /// False when a directory or path could not be enumerated; no records are removed.
    pub traversal_complete: bool,
}

struct ScanData {
    songs: Vec<Song>,
    seen: HashSet<String>,
    report: ScanReport,
}

/// A SQLite-backed index of BMS files. Async methods require a Tokio runtime.
#[derive(Clone)]
pub struct ResourceManager {
    pool: SqlitePool,
    scan_lock: Arc<Mutex<()>>,
}

impl ResourceManager {
    /// Opens or creates a database. The parent directory must already exist.
    pub async fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;
        schema::initialize(&pool).await?;
        Ok(Self {
            pool,
            scan_lock: Arc::new(Mutex::new(())),
        })
    }

    /// Recursively indexes BMS files and removes missing entries under this exact root.
    ///
    /// Symbolic links are not followed. Unreadable BMS files retain existing entries;
    /// incomplete directory traversal prevents all removals for this scan.
    pub async fn scan_directory(&self, root: impl AsRef<Path>) -> Result<ScanReport, Error> {
        let _guard = self.scan_lock.lock().await;
        let root = root.as_ref().to_path_buf();
        let (root, data) = tokio::task::spawn_blocking(move || {
            let root = fs::canonicalize(root)?;
            let root_text = path_text(&root)?.to_owned();
            Ok::<_, io::Error>((root_text, scan_files(&root)))
        })
        .await??;
        let ScanData {
            songs,
            seen,
            mut report,
        } = data;
        let mut transaction = self.pool.begin().await?;
        for song in &songs {
            let path = path_text(&song.path)?;
            sqlx::query(
                "INSERT INTO songs (root, path, title, sub_title, artist, sub_artist, genre)
                 VALUES (?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT(root, path) DO UPDATE SET
                    title = excluded.title, sub_title = excluded.sub_title,
                    artist = excluded.artist, sub_artist = excluded.sub_artist,
                    genre = excluded.genre",
            )
            .bind(&root)
            .bind(path)
            .bind(&song.title)
            .bind(&song.sub_title)
            .bind(&song.artist)
            .bind(&song.sub_artist)
            .bind(&song.genre)
            .execute(&mut *transaction)
            .await?;
        }
        if report.traversal_complete {
            let paths: Vec<String> = sqlx::query_scalar("SELECT path FROM songs WHERE root = ?")
                .bind(&root)
                .fetch_all(&mut *transaction)
                .await?;
            for path in paths {
                if !seen.contains(&path) {
                    report.removed += sqlx::query("DELETE FROM songs WHERE root = ? AND path = ?")
                        .bind(&root)
                        .bind(path)
                        .execute(&mut *transaction)
                        .await?
                        .rows_affected();
                }
            }
        }
        transaction.commit().await?;
        report.registered = songs.len();
        Ok(report)
    }

    /// Returns indexed charts for all scanned roots, ordered by root and path.
    pub async fn songs(&self) -> Result<Vec<Song>, Error> {
        let rows = sqlx::query(
            "SELECT root, path, title, sub_title, artist, sub_artist, genre
             FROM songs ORDER BY root, path",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|row| {
                Ok(Song {
                    root: PathBuf::from(row.try_get::<String, _>("root")?),
                    path: PathBuf::from(row.try_get::<String, _>("path")?),
                    title: row.try_get("title")?,
                    sub_title: row.try_get("sub_title")?,
                    artist: row.try_get("artist")?,
                    sub_artist: row.try_get("sub_artist")?,
                    genre: row.try_get("genre")?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()
            .map_err(Error::from)
    }
}

fn path_text(path: &Path) -> io::Result<&str> {
    path.to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "path is not valid Unicode"))
}

fn scan_files(root: &Path) -> ScanData {
    let mut data = ScanData {
        songs: Vec::new(),
        seen: HashSet::new(),
        report: ScanReport {
            traversal_complete: true,
            ..ScanReport::default()
        },
    };
    let mut directories = vec![root.to_path_buf()];
    while let Some(directory) = directories.pop() {
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) => {
                data.report.traversal_complete = false;
                data.report.errors.push(ScanIssue {
                    path: directory,
                    message: error.to_string(),
                });
                continue;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    data.report.traversal_complete = false;
                    data.report.errors.push(ScanIssue {
                        path: directory.clone(),
                        message: error.to_string(),
                    });
                    continue;
                }
            };
            let path = entry.path();
            let file_type = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(error) => {
                    data.report.traversal_complete = false;
                    data.report.errors.push(ScanIssue {
                        path,
                        message: error.to_string(),
                    });
                    continue;
                }
            };
            if file_type.is_dir() {
                directories.push(path);
            } else if file_type.is_file() && is_bms(&path) {
                let path_string = match path_text(&path) {
                    Ok(path) => path.to_owned(),
                    Err(error) => {
                        data.report.traversal_complete = false;
                        data.report.errors.push(ScanIssue {
                            path,
                            message: error.to_string(),
                        });
                        continue;
                    }
                };
                data.seen.insert(path_string);
                match bms_parser::parse_bms(&path) {
                    Ok(bms) => {
                        data.report
                            .warnings
                            .extend(bms.warnings().iter().map(|message| ScanIssue {
                                path: path.clone(),
                                message: message.clone(),
                            }));
                        data.songs.push(Song {
                            root: root.to_path_buf(),
                            path,
                            title: bms.title().map(str::to_owned),
                            sub_title: bms.sub_title().map(str::to_owned),
                            artist: bms.artist().map(str::to_owned),
                            sub_artist: bms.sub_artist().map(str::to_owned),
                            genre: bms.genre().map(str::to_owned),
                        });
                    }
                    Err(error) => data.report.errors.push(ScanIssue {
                        path,
                        message: error.to_string(),
                    }),
                }
            }
        }
    }
    data
}

fn is_bms(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            ["bms", "bme", "bml", "pms"]
                .iter()
                .any(|candidate| extension.eq_ignore_ascii_case(candidate))
        })
}
