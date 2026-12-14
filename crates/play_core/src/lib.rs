use std::{
    io,
    path::Path,
    time::{Duration, Instant},
};

pub mod performance;
pub mod sound;
pub use crate::performance::PerformanceCounter;
pub use crate::sound::{SoundId, SoundPlayer, SoundPlayerError};

const JUDGE_WINDOW: Duration = Duration::from_millis(100);

#[derive(Default)]
pub struct PlayCore {
    gameplay_content: GameplayContent,
    events: GamePlayEvents,
    sound_player: Option<Box<dyn SoundPlayer>>,
}

impl PlayCore {
    pub fn new(gameplay_content: GameplayContent) -> Self {
        Self {
            gameplay_content,
            events: GamePlayEvents(Vec::new()),
            sound_player: None,
        }
    }

    pub fn set_sound_player(&mut self, sound_player: impl SoundPlayer + 'static) {
        self.sound_player = Some(Box::new(sound_player));
    }

    pub fn reserve_sound(&mut self, path: impl AsRef<Path>) -> Result<SoundId, SoundPlayerError> {
        self.sound_player_mut()?.reserve(path.as_ref())
    }

    pub fn play_sound(&mut self, sound_id: SoundId) -> Result<(), SoundPlayerError> {
        self.sound_player_mut()?.play(sound_id)
    }

    pub fn dispose_sound(&mut self, sound_id: SoundId) -> Result<(), SoundPlayerError> {
        self.sound_player_mut()?.dispose(sound_id)
    }

    fn sound_player_mut(&mut self) -> Result<&mut (dyn SoundPlayer + '_), SoundPlayerError> {
        let sound_player = self.sound_player.as_mut().ok_or_else(|| {
            Box::new(io::Error::new(
                io::ErrorKind::NotConnected,
                "sound player is not configured",
            )) as SoundPlayerError
        })?;
        Ok(sound_player.as_mut())
    }

    pub fn receive_event(&mut self, event: PlayEvent) {
        log::info!("Received event: {:?}", event);
        match event {
            PlayEvent::KeyPressed(key) => {
                let lane = Single7KeysRightScratchLane::from(&key);
                let pressed_at = self.gameplay_content.elapsed();
                self.events.push(GamePlayEvent::KeyPressed(key));
                if let Some(note) = self
                    .gameplay_content
                    .single7keys_right_scratch
                    .judge_note(lane, pressed_at)
                {
                    self.events.push(GamePlayEvent::NoteJudged {
                        lane,
                        note,
                        pressed_at,
                    });
                }
            }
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

    fn judge_note(
        &mut self,
        lane: Single7KeysRightScratchLane,
        pressed_at: Duration,
    ) -> Option<Note> {
        let objects = match lane {
            Single7KeysRightScratchLane::RightScratch => &mut self.right_scratch,
            _ => &mut self.keys[lane.index()],
        };
        let index = objects
            .iter()
            .enumerate()
            .filter_map(|(index, object)| {
                let GameObject::Note(note) = object;
                let distance = note.hit_at.abs_diff(pressed_at);
                (distance <= JUDGE_WINDOW).then_some((index, distance, note.hit_at))
            })
            .min_by_key(|&(_, distance, hit_at)| (distance, hit_at))
            .map(|(index, _, _)| index)?;
        let GameObject::Note(note) = objects.remove(index);
        Some(note)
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

impl From<&KeyPressed> for Single7KeysRightScratchLane {
    fn from(key: &KeyPressed) -> Self {
        match key {
            KeyPressed::Key1 => Self::Key1,
            KeyPressed::Key2 => Self::Key2,
            KeyPressed::Key3 => Self::Key3,
            KeyPressed::Key4 => Self::Key4,
            KeyPressed::Key5 => Self::Key5,
            KeyPressed::Key6 => Self::Key6,
            KeyPressed::Key7 => Self::Key7,
            KeyPressed::RightScratch => Self::RightScratch,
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
        GameMode, GameObject, GamePlayEvent, GameplayContent, KeyPressed, KeyReleased, MenuInput,
        Note, PlayCore, PlayEvent, ResultScreen, Single7KeysRightScratch,
        Single7KeysRightScratchLane, SoundId, SoundPlayer, SoundPlayerError, TitleSelection,
    };
    use std::{
        path::PathBuf,
        sync::{Arc, Mutex},
        time::Duration,
    };

    #[derive(Debug, PartialEq, Eq)]
    enum SoundPlayerCall {
        Reserve(PathBuf),
        Play(SoundId),
        Dispose(SoundId),
    }

    struct RecordingSoundPlayer(Arc<Mutex<Vec<SoundPlayerCall>>>);

    impl SoundPlayer for RecordingSoundPlayer {
        fn reserve(&mut self, path: &std::path::Path) -> Result<SoundId, SoundPlayerError> {
            self.0
                .lock()
                .unwrap()
                .push(SoundPlayerCall::Reserve(path.to_path_buf()));
            Ok(SoundId::new(1))
        }

        fn play(&mut self, sound_id: SoundId) -> Result<(), SoundPlayerError> {
            self.0.lock().unwrap().push(SoundPlayerCall::Play(sound_id));
            Ok(())
        }

        fn dispose(&mut self, sound_id: SoundId) -> Result<(), SoundPlayerError> {
            self.0
                .lock()
                .unwrap()
                .push(SoundPlayerCall::Dispose(sound_id));
            Ok(())
        }
    }

    #[test]
    fn delegates_sound_lifecycle_to_the_injected_player() {
        let sound_calls = Arc::new(Mutex::new(Vec::new()));
        let mut core = PlayCore::default();
        core.set_sound_player(RecordingSoundPlayer(Arc::clone(&sound_calls)));
        let path = PathBuf::from("sample.wav");

        let sound_id = core.reserve_sound(&path).unwrap();
        core.play_sound(sound_id).unwrap();
        core.dispose_sound(sound_id).unwrap();

        assert_eq!(
            *sound_calls.lock().unwrap(),
            vec![
                SoundPlayerCall::Reserve(path),
                SoundPlayerCall::Play(sound_id),
                SoundPlayerCall::Dispose(sound_id),
            ]
        );
    }

    #[test]
    fn reports_when_sound_player_is_not_configured() {
        let error = PlayCore::default().play_sound(SoundId::new(0)).unwrap_err();
        assert_eq!(
            error.downcast_ref::<std::io::Error>().unwrap().kind(),
            std::io::ErrorKind::NotConnected
        );
    }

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

    #[test]
    fn pressed_keys_map_to_their_lanes() {
        let keys = [
            KeyPressed::Key1,
            KeyPressed::Key2,
            KeyPressed::Key3,
            KeyPressed::Key4,
            KeyPressed::Key5,
            KeyPressed::Key6,
            KeyPressed::Key7,
            KeyPressed::RightScratch,
        ];
        for (index, key) in keys.iter().enumerate() {
            assert_eq!(Single7KeysRightScratchLane::from(key).index(), index);
        }
    }

    #[test]
    fn judge_window_includes_both_boundaries_and_excludes_outside() {
        let hit_at = Duration::from_secs(1);
        for offset_ms in [-101i64, -100, 0, 100, 101] {
            let mut keys: [Vec<GameObject>; 7] = std::array::from_fn(|_| Vec::new());
            keys[0].push(GameObject::Note(Note::new(hit_at)));
            let mut mode = Single7KeysRightScratch::new(keys, Vec::new());
            let pressed_at = Duration::from_millis((1000 + offset_ms) as u64);

            let result = mode.judge_note(Single7KeysRightScratchLane::Key1, pressed_at);
            assert_eq!(
                result,
                (offset_ms.abs() <= 100).then_some(Note::new(hit_at))
            );
            assert_eq!(mode.keys()[0].is_empty(), result.is_some());
        }
    }

    #[test]
    fn judges_nearest_note_once_and_breaks_ties_by_earlier_time() {
        let mut keys: [Vec<GameObject>; 7] = std::array::from_fn(|_| Vec::new());
        for millis in [1050, 980, 1020] {
            keys[0].push(GameObject::Note(Note::new(Duration::from_millis(millis))));
        }
        keys[1].push(GameObject::Note(Note::new(Duration::from_secs(1))));
        let mut mode = Single7KeysRightScratch::new(keys, Vec::new());
        let pressed_at = Duration::from_secs(1);

        for millis in [980, 1020, 1050] {
            assert_eq!(
                mode.judge_note(Single7KeysRightScratchLane::Key1, pressed_at),
                Some(Note::new(Duration::from_millis(millis)))
            );
        }
        assert_eq!(
            mode.judge_note(Single7KeysRightScratchLane::Key1, pressed_at),
            None
        );
        assert_eq!(mode.keys()[1].len(), 1);
    }

    #[test]
    fn receive_event_emits_judgement_and_preserves_input_events() {
        let note = Note::new(Duration::ZERO);
        let mut core = PlayCore::new(GameplayContent::new(Single7KeysRightScratch::new(
            std::array::from_fn(|_| Vec::new()),
            vec![GameObject::Note(note)],
        )));

        core.receive_event(PlayEvent::KeyPressed(KeyPressed::RightScratch));
        match core.pop_event() {
            Some(GamePlayEvent::NoteJudged {
                lane,
                note: judged_note,
                pressed_at,
            }) => {
                assert_eq!(lane, Single7KeysRightScratchLane::RightScratch);
                assert_eq!(judged_note, note);
                assert!(pressed_at <= super::JUDGE_WINDOW);
            }
            _ => panic!("expected note judgement"),
        }
        assert!(matches!(
            core.pop_event(),
            Some(GamePlayEvent::KeyPressed(KeyPressed::RightScratch))
        ));
        assert!(
            core.gameplay_content()
                .single7keys_right_scratch()
                .right_scratch()
                .is_empty()
        );

        core.receive_event(PlayEvent::KeyPressed(KeyPressed::RightScratch));
        core.receive_event(PlayEvent::KeyReleased(KeyReleased::RightScratch));
        assert!(matches!(
            core.pop_event(),
            Some(GamePlayEvent::KeyReleased(KeyReleased::RightScratch))
        ));
        assert!(matches!(
            core.pop_event(),
            Some(GamePlayEvent::KeyPressed(KeyPressed::RightScratch))
        ));
        assert!(core.pop_event().is_none());
    }

    #[test]
    fn game_mode_exposes_only_the_active_screen() {
        let mut game_mode = GameMode::default();
        assert_eq!(game_mode.current_screen_name(), "TitleScreen");
        assert!(game_mode.play_core_mut().is_none());

        game_mode = GameMode::Result(ResultScreen);
        assert_eq!(game_mode.current_screen_name(), "ResultScreen");
        assert!(game_mode.play_core_mut().is_none());
    }

    #[test]
    fn title_navigation_selects_and_starts_a_fresh_demo() {
        let mut mode = GameMode::default();
        mode.receive_menu_input(MenuInput::Up);
        assert!(
            matches!(&mode, GameMode::Title(screen) if screen.selected() == TitleSelection::PlayDemo)
        );
        mode.receive_menu_input(MenuInput::Down);
        mode.receive_menu_input(MenuInput::Down);
        assert!(
            matches!(&mode, GameMode::Title(screen) if screen.selected() == TitleSelection::Menu)
        );
        mode.receive_menu_input(MenuInput::Up);
        mode.receive_menu_input(MenuInput::Confirm);
        assert!(matches!(&mode, GameMode::Play(_)));
        assert_eq!(
            mode.play_core_mut()
                .unwrap()
                .gameplay_content()
                .single7keys_right_scratch()
                .objects()
                .count(),
            5
        );
    }

    #[test]
    fn menu_selection_opens_play_menu_and_can_return_to_title() {
        let mut mode = GameMode::default();
        mode.receive_menu_input(MenuInput::Down);
        mode.receive_menu_input(MenuInput::Confirm);
        assert!(matches!(&mode, GameMode::PlayMenu(_)));
        mode.receive_menu_input(MenuInput::Confirm);
        assert!(matches!(&mode, GameMode::PlayMenu(_)));
        mode.receive_menu_input(MenuInput::Back);
        assert!(
            matches!(&mode, GameMode::Title(screen) if screen.selected() == TitleSelection::PlayDemo)
        );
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
    NoteJudged {
        lane: Single7KeysRightScratchLane,
        note: Note,
        pressed_at: Duration,
    },
    Back,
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
}

pub enum GameMode {
    Title(TitleScreen),
    UserSelect(UserSelectScreen),
    PlayMenu(PlayMenuScreen),
    ModeSelect(ModeSelectScreen),
    PracticeSelect(PracticeSelectScreen),
    SongSelect(SongSelectScreen),
    Play(PlayCore),
    Result(ResultScreen),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuInput {
    Up,
    Down,
    Confirm,
    Back,
}

impl GameMode {
    pub fn current_screen_name(&self) -> &str {
        match self {
            Self::Title(_) => "TitleScreen",
            Self::UserSelect(_) => "UserSelectScreen",
            Self::PlayMenu(_) => "PlayMenuScreen",
            Self::ModeSelect(_) => "ModeSelectScreen",
            Self::PracticeSelect(_) => "PracticeSelectScreen",
            Self::SongSelect(_) => "SongSelectScreen",
            Self::Play(_) => "PlayScreen",
            Self::Result(_) => "ResultScreen",
        }
    }

    pub fn play_core_mut(&mut self) -> Option<&mut PlayCore> {
        match self {
            Self::Play(play_core) => Some(play_core),
            _ => None,
        }
    }

    /// Returns whether the menu cursor moved.
    pub fn receive_menu_input(&mut self, input: MenuInput) -> bool {
        match self {
            Self::Title(screen) => match input {
                MenuInput::Up | MenuInput::Down => {
                    let selection = if input == MenuInput::Up {
                        TitleSelection::PlayDemo
                    } else {
                        TitleSelection::Menu
                    };
                    let moved = screen.selected != selection;
                    screen.selected = selection;
                    return moved;
                }
                MenuInput::Confirm => {
                    *self = match screen.selected {
                        TitleSelection::PlayDemo => Self::Play(PlayCore::default()),
                        TitleSelection::Menu => Self::PlayMenu(PlayMenuScreen),
                    }
                }
                MenuInput::Back => {}
            },
            Self::PlayMenu(_) if input == MenuInput::Back => {
                *self = Self::Title(TitleScreen::default());
            }
            _ => {}
        }
        false
    }
}

impl Default for GameMode {
    fn default() -> Self {
        Self::Title(TitleScreen::default())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TitleSelection {
    #[default]
    PlayDemo,
    Menu,
}

#[derive(Default)]
pub struct TitleScreen {
    selected: TitleSelection,
}

impl TitleScreen {
    pub fn selected(&self) -> TitleSelection {
        self.selected
    }
}

#[derive(Default)]
pub struct UserSelectScreen;

#[derive(Default)]
pub struct PlayMenuScreen;

#[derive(Default)]
pub struct ModeSelectScreen;

#[derive(Default)]
pub struct PracticeSelectScreen;

#[derive(Default)]
pub struct SongSelectScreen;

#[derive(Default)]
pub struct ResultScreen;
