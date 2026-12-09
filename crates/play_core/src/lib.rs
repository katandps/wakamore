use std::time::{Duration, Instant};

pub mod performance;
pub use crate::performance::PerformanceCounter;

#[derive(Default)]
pub struct PlayCore {
    gameplay_content: GameplayContent,
    events: GamePlayEvents,
}

impl PlayCore {
    pub fn new(gameplay_content: GameplayContent) -> Self {
        Self {
            gameplay_content,
            events: GamePlayEvents(Vec::new()),
        }
    }

    pub fn receive_event(&mut self, event: PlayEvent) {
        log::info!("Received event: {:?}", event);
        match event {
            PlayEvent::KeyPressed(key) => self.events.0.push(GamePlayEvent::KeyPressed(key)),
            PlayEvent::KeyReleased(key) => self.events.0.push(GamePlayEvent::KeyReleased(key)),
            PlayEvent::None => self.events.push(GamePlayEvent::None),
        }
    }

    pub fn pop_event(&mut self) -> Option<GamePlayEvent> {
        self.events.pop()
    }

    pub fn gameplay_content(&self) -> &GameplayContent {
        &self.gameplay_content
    }
}

pub struct GameplayContent {
    started_at: Instant,
    single7keys_right_scratch: Single7KeysRightScratch,
}

impl Default for GameplayContent {
    fn default() -> Self {
        let mut keys: [Vec<GameObject>; 7] = std::array::from_fn(|_| Vec::new());
        keys[3].push(GameObject::Note(Note::new(Duration::from_secs(2))));
        keys[1].push(GameObject::Note(Note::new(Duration::from_secs(4))));
        keys[5].push(GameObject::Note(Note::new(Duration::from_secs(6))));
        keys[2].push(GameObject::Note(Note::new(Duration::from_secs(8))));

        Self::new(Single7KeysRightScratch::new(
            keys,
            vec![GameObject::Note(Note::new(Duration::from_secs(10)))],
        ))
    }
}

impl GameplayContent {
    pub fn new(single7keys_right_scratch: Single7KeysRightScratch) -> Self {
        Self {
            started_at: Instant::now(),
            single7keys_right_scratch,
        }
    }

    pub fn single7keys_right_scratch(&self) -> &Single7KeysRightScratch {
        &self.single7keys_right_scratch
    }

    pub fn elapsed(&self) -> Duration {
        self.started_at.elapsed()
    }
}

pub struct Single7KeysRightScratch {
    keys: [Vec<GameObject>; 7],
    right_scratch: Vec<GameObject>,
    judge_line: JudgeLine,
}

impl Single7KeysRightScratch {
    pub fn new(keys: [Vec<GameObject>; 7], right_scratch: Vec<GameObject>) -> Self {
        Self {
            keys,
            right_scratch,
            judge_line: JudgeLine,
        }
    }

    pub fn keys(&self) -> &[Vec<GameObject>; 7] {
        &self.keys
    }

    pub fn right_scratch(&self) -> &[GameObject] {
        &self.right_scratch
    }

    pub fn judge_line(&self) -> &JudgeLine {
        &self.judge_line
    }

    pub fn objects(&self) -> impl Iterator<Item = (Single7KeysRightScratchLane, &GameObject)> + '_ {
        self.keys
            .iter()
            .enumerate()
            .flat_map(|(index, objects)| {
                let lane = Single7KeysRightScratchLane::KEY_LANES[index];
                objects.iter().map(move |object| (lane, object))
            })
            .chain(
                self.right_scratch
                    .iter()
                    .map(|object| (Single7KeysRightScratchLane::RightScratch, object)),
            )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Single7KeysRightScratchLane {
    Key1,
    Key2,
    Key3,
    Key4,
    Key5,
    Key6,
    Key7,
    RightScratch,
}

impl Single7KeysRightScratchLane {
    const KEY_LANES: [Self; 7] = [
        Self::Key1,
        Self::Key2,
        Self::Key3,
        Self::Key4,
        Self::Key5,
        Self::Key6,
        Self::Key7,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Key1 => 0,
            Self::Key2 => 1,
            Self::Key3 => 2,
            Self::Key4 => 3,
            Self::Key5 => 4,
            Self::Key6 => 5,
            Self::Key7 => 6,
            Self::RightScratch => 7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameObject {
    Note(Note),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    pub hit_at: Duration,
}

impl Note {
    pub const fn new(hit_at: Duration) -> Self {
        Self { hit_at }
    }
}

pub struct JudgeLine;

#[cfg(test)]
mod tests {
    use super::{
        GameObject, GameplayContent, Note, Single7KeysRightScratch, Single7KeysRightScratchLane,
    };
    use std::time::Duration;

    #[test]
    fn gameplay_objects_are_owned_by_the_mode_lanes() {
        let mut keys: [Vec<GameObject>; 7] = std::array::from_fn(|_| Vec::new());
        keys[2].push(GameObject::Note(Note::new(Duration::from_secs(1))));
        let content = GameplayContent::new(Single7KeysRightScratch::new(
            keys,
            vec![GameObject::Note(Note::new(Duration::from_secs(2)))],
        ));

        let objects: Vec<_> = content.single7keys_right_scratch().objects().collect();
        assert_eq!(objects.len(), 2);
        assert_eq!(objects[0].0, Single7KeysRightScratchLane::Key3);
        assert_eq!(objects[1].0, Single7KeysRightScratchLane::RightScratch);
    }
}

#[derive(Debug)]
pub enum PlayEvent {
    None,
    KeyPressed(KeyPressed),
    KeyReleased(KeyReleased),
}

#[derive(Debug)]
pub enum KeyPressed {
    Key1,
    Key2,
    Key3,
    Key4,
    Key5,
    Key6,
    Key7,
    RightScratch,
}

#[derive(Debug)]
pub enum KeyReleased {
    Key1,
    Key2,
    Key3,
    Key4,
    Key5,
    Key6,
    Key7,
    RightScratch,
    ToggleDebugWindow,
}

pub enum GamePlayEvent {
    None,
    KeyPressed(KeyPressed),
    KeyReleased(KeyReleased),
}

#[derive(Default)]
pub struct GamePlayEvents(Vec<GamePlayEvent>);

impl GamePlayEvents {
    pub fn push(&mut self, event: GamePlayEvent) {
        self.0.push(event);
    }

    pub fn pop(&mut self) -> Option<GamePlayEvent> {
        self.0.pop()
    }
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
