use std::time::{Duration, Instant};

pub mod performance;
pub use crate::performance::PerformanceCounter;

#[derive(Default)]
pub struct PlayCore {
    gameplay_content: GameplayContent,
}

impl PlayCore {
    pub fn receive_event(&mut self, event: PlayEvent) {
        log::info!("Received event: {:?}", event);
        // Handle the received event here
    }

    pub fn gameplay_content(&self) -> &GameplayContent {
        &self.gameplay_content
    }
}

pub struct GameplayContent {
    started_at: Instant,
    lane_count: usize,
    notes: Vec<Note>,
    judge_line: JudgeLine,
}

impl Default for GameplayContent {
    fn default() -> Self {
        Self::new(
            7,
            vec![
                Note::new(3, Duration::from_secs(2)),
                Note::new(1, Duration::from_secs(4)),
                Note::new(5, Duration::from_secs(6)),
                Note::new(2, Duration::from_secs(8)),
            ],
        )
    }
}

impl GameplayContent {
    pub fn new(lane_count: usize, notes: Vec<Note>) -> Self {
        assert!(lane_count > 0, "レーン数は1以上である必要があります");
        assert!(
            notes.iter().all(|note| note.lane < lane_count),
            "ノートのレーン番号がレーン数の範囲外です"
        );
        Self {
            started_at: Instant::now(),
            lane_count,
            notes,
            judge_line: JudgeLine,
        }
    }

    pub fn lane_count(&self) -> usize {
        self.lane_count
    }

    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    pub fn judge_line(&self) -> &JudgeLine {
        &self.judge_line
    }

    pub fn elapsed(&self) -> Duration {
        self.started_at.elapsed()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    pub lane: usize,
    pub hit_at: Duration,
}

impl Note {
    pub const fn new(lane: usize, hit_at: Duration) -> Self {
        Self { lane, hit_at }
    }
}

pub struct JudgeLine;

#[derive(Debug)]
pub enum PlayEvent {
    None,
    KeyPressed(KeyPressed),
    KeyReleased(KeyReleased),
}

#[derive(Debug)]
pub enum KeyPressed {
    Key1,
}

#[derive(Debug)]
pub enum KeyReleased {
    Key1,
    ToggleDebugWindow,
}

pub struct AppState {
    pub screen_manager: GameMode,
    pub performance: PerformanceCounter,
    pub play_core: PlayCore,
}

pub struct GameMode;

impl GameMode {
    pub fn current_screen_name(&self) -> &str {
        "MainScreen"
    }
}
