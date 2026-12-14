use std::{
    fs, io,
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
}

#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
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
        let config: Self = toml::from_str(&source).map_err(|source| Error::Parse {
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
}
