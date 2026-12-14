use std::error::Error;
use std::path::Path;

pub type SoundPlayerError = Box<dyn Error + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SoundId(u64);

impl SoundId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn value(self) -> u64 {
        self.0
    }
}

pub trait SoundPlayer {
    fn reserve(&mut self, path: &Path) -> Result<SoundId, SoundPlayerError>;
    fn play(&mut self, sound_id: SoundId) -> Result<(), SoundPlayerError>;
    fn dispose(&mut self, sound_id: SoundId) -> Result<(), SoundPlayerError>;
}
