use std::{fs, io, path::Path};

use play_chart::{FakeTimeline, PlayChart, PlayChartMetaData, PlayChartWarnings};

#[derive(Debug)]
pub struct Bms {
    inner: bms_rs::bms::model::Bms,
    warnings: Vec<String>,
}

impl PlayChartMetaData for Bms {
    fn title(&self) -> Option<&str> {
        self.inner.music_info.title.as_deref()
    }

    fn sub_title(&self) -> Option<&str> {
        self.inner.music_info.subtitle.as_deref()
    }

    fn artist(&self) -> Option<&str> {
        self.inner.music_info.artist.as_deref()
    }

    fn sub_artist(&self) -> Option<&str> {
        self.inner.music_info.sub_artist.as_deref()
    }

    fn genre(&self) -> Option<&str> {
        self.inner.music_info.genre.as_deref()
    }

    fn timeline(&self) -> &impl play_chart::Timeline {
        &FakeTimeline()
    }
}

impl PlayChartWarnings for Bms {
    fn warnings(&self) -> &[String] {
        &self.warnings
    }
}

impl PlayChart for Bms {}

/// Reads and parses a UTF-8 BMS file synchronously.
/// Parsing failures are returned as `io::ErrorKind::InvalidData`.
pub fn parse_bms(file_path: impl AsRef<Path>) -> io::Result<Bms> {
    let source = fs::read_to_string(file_path)?;
    let output = bms_rs::bms::parse_bms(&source, bms_rs::bms::default_config());
    let inner = output
        .bms
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;

    Ok(Bms {
        inner,
        warnings: output
            .warnings
            .into_iter()
            .map(|warning| warning.to_string())
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn temp_path() -> std::path::PathBuf {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        std::env::temp_dir().join(format!(
            "wakamore-bms-parser-{}-{}.bms",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn reads_music_information_from_file() {
        let path = temp_path();
        fs::write(
            &path,
            "#TITLE Test Song\n#ARTIST Test Artist\n#GENRE Test Genre\n#BPM 120\n",
        )
        .unwrap();

        let result = parse_bms(&path);
        fs::remove_file(&path).unwrap();
        let bms = result.unwrap();

        assert_eq!(bms.title(), Some("Test Song"));
        assert_eq!(bms.artist(), Some("Test Artist"));
        assert_eq!(bms.genre(), Some("Test Genre"));
    }

    #[test]
    fn returns_error_for_missing_file() {
        let error = parse_bms(temp_path()).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn rejects_non_utf8_file() {
        let path = temp_path();
        fs::write(&path, [0xff]).unwrap();

        let result = parse_bms(&path);
        fs::remove_file(&path).unwrap();

        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
    }
}
