use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
};

use serde::Deserialize;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to read configuration file {path:?}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("failed to parse configuration file {path:?}: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
    #[error("song_search_roots[{index}] in {path:?} is empty")]
    EmptyRoot { path: PathBuf, index: usize },
    #[error("invalid song root {path:?}: {source}")]
    InvalidRoot {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("song root is not valid Unicode: {0:?}")]
    NonUnicodeRoot(PathBuf),
    #[error("failed to write configuration file {path:?}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("failed to edit configuration file {path:?}: {source}")]
    Edit {
        path: PathBuf,
        #[source]
        source: toml_edit::TomlError,
    },
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Config {
    /// Relative paths are interpreted relative to the process's current working directory.
    pub song_search_roots: Vec<PathBuf>,
}

impl Config {
    /// Loads a TOML file, or returns an empty configuration if the file does not exist.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        let source = match fs::read_to_string(path) {
            Ok(source) => source,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(source) => {
                return Err(Error::Read {
                    path: path.to_path_buf(),
                    source,
                });
            }
        };
        Self::parse(path, &source)
    }

    fn parse(path: &Path, text: &str) -> Result<Self, Error> {
        let config: Self = toml::from_str(text).map_err(|source| Error::Parse {
            path: path.to_path_buf(),
            source,
        })?;
        if let Some(index) = config
            .song_search_roots
            .iter()
            .position(|root| root.as_os_str().is_empty())
        {
            return Err(Error::EmptyRoot {
                path: path.to_path_buf(),
                index,
            });
        }
        Ok(config)
    }

    /// Adds an existing folder to the configuration without discarding other TOML entries.
    /// Returns the reloaded configuration and whether a root was added.
    pub fn add_song_search_root(
        path: impl AsRef<Path>,
        root: impl AsRef<Path>,
    ) -> Result<(Self, bool), Error> {
        let path = path.as_ref();
        let root = root.as_ref();
        let root_text = root
            .to_str()
            .ok_or_else(|| Error::NonUnicodeRoot(root.to_path_buf()))?;
        let resolved = fs::canonicalize(root).map_err(|source| Error::InvalidRoot {
            path: root.to_path_buf(),
            source,
        })?;
        if !fs::metadata(&resolved)
            .map_err(|source| Error::InvalidRoot {
                path: root.to_path_buf(),
                source,
            })?
            .is_dir()
        {
            return Err(Error::InvalidRoot {
                path: root.to_path_buf(),
                source: io::Error::new(io::ErrorKind::InvalidInput, "not a directory"),
            });
        }

        let source = match fs::read_to_string(path) {
            Ok(source) => source,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                "song_search_roots = []\n".to_owned()
            }
            Err(source) => {
                return Err(Error::Read {
                    path: path.to_path_buf(),
                    source,
                });
            }
        };
        let mut config = Self::parse(path, &source)?;
        if config.song_search_roots.iter().any(|existing| {
            existing == root || fs::canonicalize(existing).is_ok_and(|path| path == resolved)
        }) {
            return Ok((config, false));
        }
        let mut document: toml_edit::DocumentMut =
            source.parse().map_err(|source| Error::Edit {
                path: path.to_path_buf(),
                source,
            })?;
        let roots = document["song_search_roots"]
            .as_array_mut()
            .expect("validated song_search_roots must be an array");
        roots.push(root_text);
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut temporary =
            tempfile::NamedTempFile::new_in(parent).map_err(|source| Error::Write {
                path: path.to_path_buf(),
                source,
            })?;
        temporary
            .write_all(document.to_string().as_bytes())
            .and_then(|_| temporary.as_file().sync_all())
            .map_err(|source| Error::Write {
                path: path.to_path_buf(),
                source,
            })?;
        temporary.persist(path).map_err(|error| Error::Write {
            path: path.to_path_buf(),
            source: error.error,
        })?;
        config.song_search_roots.push(root.to_path_buf());
        Ok((config, true))
    }
}
