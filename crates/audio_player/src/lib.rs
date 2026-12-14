use std::{collections::HashMap, error::Error, fs::File, io, path::Path};

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source, buffer::SamplesBuffer};

use play_core::{SoundId, SoundPlayerError};

/// Plays audio files through the default output device.
///
/// The device sink and active players are kept alive by this type. Multiple files
/// can be played at once, which allows short sounds to overlap.
pub struct AudioPlayer {
    device_sink: MixerDeviceSink,
    sounds: HashMap<SoundId, SamplesBuffer>,
    active_players: Vec<(SoundId, Player)>,
    next_sound_id: u64,
}

impl AudioPlayer {
    /// Opens the default audio output device.
    pub fn new() -> Result<Self, Box<dyn Error + Send + Sync>> {
        Ok(Self {
            device_sink: DeviceSinkBuilder::open_default_sink()?,
            sounds: HashMap::new(),
            active_players: Vec::new(),
            next_sound_id: 1,
        })
    }

    /// Loads and decodes a file so it can be played without further disk access.
    pub fn reserve(&mut self, path: impl AsRef<Path>) -> Result<SoundId, SoundPlayerError> {
        let sound = load_sound(path)?;
        let next_sound_id = self
            .next_sound_id
            .checked_add(1)
            .ok_or_else(|| io::Error::other("sound ID space exhausted"))?;
        let sound_id = SoundId::new(self.next_sound_id);
        self.next_sound_id = next_sound_id;
        self.sounds.insert(sound_id, sound);
        Ok(sound_id)
    }

    /// Starts playing a previously reserved sound.
    pub fn play(&mut self, sound_id: SoundId) -> Result<(), SoundPlayerError> {
        let sound = self
            .sounds
            .get(&sound_id)
            .ok_or_else(|| unknown_sound(sound_id))?;
        self.active_players.retain(|(_, player)| !player.empty());
        let player = Player::connect_new(self.device_sink.mixer());
        player.append(sound.clone());
        self.active_players.push((sound_id, player));

        Ok(())
    }

    /// Releases a reserved sound and stops its active playback.
    pub fn dispose(&mut self, sound_id: SoundId) -> Result<(), SoundPlayerError> {
        self.sounds
            .remove(&sound_id)
            .ok_or_else(|| unknown_sound(sound_id))?;
        self.active_players.retain(|(active_id, player)| {
            if *active_id == sound_id {
                player.stop();
                false
            } else {
                !player.empty()
            }
        });
        Ok(())
    }

    /// Stops all currently playing files.
    pub fn stop_all(&mut self) {
        for (_, player) in self.active_players.drain(..) {
            player.stop();
        }
    }
}

impl play_core::SoundPlayer for AudioPlayer {
    fn reserve(&mut self, path: &Path) -> Result<SoundId, SoundPlayerError> {
        AudioPlayer::reserve(self, path)
    }

    fn play(&mut self, sound_id: SoundId) -> Result<(), SoundPlayerError> {
        AudioPlayer::play(self, sound_id)
    }

    fn dispose(&mut self, sound_id: SoundId) -> Result<(), SoundPlayerError> {
        AudioPlayer::dispose(self, sound_id)
    }
}

fn unknown_sound(sound_id: SoundId) -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        format!("sound ID {} is not reserved", sound_id.value()),
    )
}

fn load_sound(path: impl AsRef<Path>) -> Result<SamplesBuffer, Box<dyn Error + Send + Sync>> {
    let decoder = Decoder::try_from(File::open(path)?)?;
    let channels = decoder.channels();
    let sample_rate = decoder.sample_rate();
    let samples = decoder.collect::<Vec<_>>();
    if samples.is_empty() {
        return Err(
            io::Error::new(io::ErrorKind::InvalidData, "audio file contains no samples").into(),
        );
    }

    Ok(SamplesBuffer::new(channels, sample_rate, samples))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::atomic::{AtomicUsize, Ordering},
    };

    fn write_wav(path: &Path) {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&40u32.to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&8000u32.to_le_bytes());
        wav.extend_from_slice(&16000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&4u32.to_le_bytes());
        wav.extend_from_slice(&[0, 0, 0xff, 0x7f]);
        fs::write(path, wav).unwrap();
    }

    #[test]
    fn loads_audio_samples_before_playback() {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "wakamore-audio-player-{}-{}.wav",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        write_wav(&path);

        let result = load_sound(&path);
        fs::remove_file(&path).unwrap();
        let sound = result.unwrap();

        assert_eq!(sound.channels().get(), 1);
        assert_eq!(sound.sample_rate().get(), 8000);
        assert_eq!(sound.clone().count(), 2);
    }
}
