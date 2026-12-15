use app_config::Config;
use audio_player::AudioPlayer;
use debug_window::DebugWindow;
use loop_manager::LoopManager;
use main_window::MainWindow;
use play_core::AppState;
use play_core::GameMode;
use play_core::MenuInput;
use play_core::PerformanceCounter;
use play_core::{ConfigSelection, RootListScreen};
use play_core::{KeyPressed, KeyReleased, PlayEvent};
use play_core::{SoundId, SoundPlayer, SoundPlayerError};
use resource_manager::{ResourceManager, ScanReport};
use std::sync::mpsc;
use std::time::Duration;
use std::time::Instant;
use winit::{
    application::ApplicationHandler,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::WindowId,
};

pub const MAIN_LOOP_PERIOD: Duration = Duration::from_nanos(1_000_000_000 / 3000);
pub const RENDER_PERIOD: Duration = Duration::from_nanos(1_000_000_000 / 240);
const CONFIG_PATH: &str = "config.toml";
const DATABASE_PATH: &str = "songs.sqlite";

enum ResourceResult {
    Folder(Result<Option<(Config, bool)>, String>),
    Scan(Result<ScanReport, String>),
}

pub struct App {
    main_window: Option<MainWindow>,
    debug_window: Option<DebugWindow>,
    app_state: AppState,
    main_loop: LoopManager,
    menu_sound: Option<MenuSound>,
    config: Config,
    runtime: tokio::runtime::Runtime,
    resource_sender: mpsc::Sender<ResourceResult>,
    resource_receiver: mpsc::Receiver<ResourceResult>,
    resource_busy: bool,
}

struct MenuSound {
    player: Box<dyn SoundPlayer>,
    cursor_move: SoundId,
}

impl MenuSound {
    fn new(mut player: impl SoundPlayer + 'static) -> Result<Self, SoundPlayerError> {
        let cursor_move = player.reserve(std::path::Path::new("resources/cursor_move.wav"))?;
        Ok(Self {
            player: Box::new(player),
            cursor_move,
        })
    }
}

impl App {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let config = Config::load(CONFIG_PATH)?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()?;
        let (resource_sender, resource_receiver) = mpsc::channel();
        let menu_sound = match AudioPlayer::new().and_then(MenuSound::new) {
            Ok(sound) => Some(sound),
            Err(error) => {
                log::error!("メニュー効果音の初期化に失敗しました: {error}");
                None
            }
        };
        Ok(Self {
            main_window: None,
            debug_window: None,
            app_state: AppState {
                screen_manager: GameMode::default(),
                performance: PerformanceCounter::default(),
                resource_status: String::new(),
            },
            main_loop: LoopManager::new(Instant::now(), MAIN_LOOP_PERIOD),
            menu_sound,
            config,
            runtime,
            resource_sender,
            resource_receiver,
            resource_busy: false,
        })
    }

    fn create_windows(&mut self, event_loop: &ActiveEventLoop) {
        if self.main_window.is_some() && self.debug_window.is_some() {
            return;
        }

        self.main_window = Some(pollster::block_on(MainWindow::initialize(
            event_loop,
            LoopManager::new(Instant::now(), RENDER_PERIOD),
        )));
        self.debug_window = Some(pollster::block_on(DebugWindow::initialize(
            event_loop,
            LoopManager::new(Instant::now(), RENDER_PERIOD),
        )));
    }

    fn handle_menu(&mut self, input: MenuInput) {
        if input == MenuInput::Confirm {
            match &self.app_state.screen_manager {
                GameMode::Config(screen) if screen.selected() == ConfigSelection::AddFolder => {
                    if !self.resource_busy {
                        self.select_folder();
                    }
                    return;
                }
                GameMode::Config(screen) if screen.selected() == ConfigSelection::Folders => {
                    self.app_state.screen_manager = GameMode::RootList(RootListScreen::new(
                        self.config.song_search_roots.clone(),
                    ));
                    return;
                }
                GameMode::RootList(screen) => {
                    let root = screen.selected().cloned();
                    if !self.resource_busy {
                        if let Some(root) = root {
                            self.scan_folder(root);
                        } else {
                            self.app_state.resource_status = "No folder selected.".to_owned();
                        }
                    }
                    return;
                }
                _ => {}
            }
        }
        handle_menu_input(
            &mut self.app_state.screen_manager,
            self.menu_sound.as_mut(),
            input,
        );
    }

    fn select_folder(&mut self) {
        self.resource_busy = true;
        self.app_state.resource_status = "Select a folder...".to_owned();
        let sender = self.resource_sender.clone();
        let window = self.main_window.as_ref().map(|window| window.window);
        let task = self.runtime.spawn(async move {
            let mut dialog = rfd::AsyncFileDialog::new().set_title("Select song folder");
            if let Some(window) = window {
                dialog = dialog.set_parent(window);
            }
            if let Some(folder) = dialog.pick_folder().await {
                let path = folder.path().to_path_buf();
                match tokio::task::spawn_blocking(move || {
                    Config::add_song_search_root(CONFIG_PATH, path)
                        .map_err(|error| error.to_string())
                })
                .await
                {
                    Ok(result) => result.map(Some),
                    Err(error) => Err(format!("Configuration task failed: {error}")),
                }
            } else {
                Ok(None)
            }
        });
        self.runtime.spawn(async move {
            let result = task
                .await
                .unwrap_or_else(|error| Err(format!("Folder selection task failed: {error}")));
            let _ = sender.send(ResourceResult::Folder(result));
        });
    }

    fn scan_folder(&mut self, root: std::path::PathBuf) {
        self.resource_busy = true;
        self.app_state.resource_status = format!("Updating database: {}", root.display());
        let sender = self.resource_sender.clone();
        let task = self.runtime.spawn(async move {
            Self::scan_database(DATABASE_PATH, root)
                .await
                .map_err(|error| error.to_string())
        });
        self.runtime.spawn(async move {
            let result = task
                .await
                .unwrap_or_else(|error| Err(format!("Database task failed: {error}")));
            let _ = sender.send(ResourceResult::Scan(result));
        });
    }

    async fn scan_database(
        database: impl AsRef<std::path::Path>,
        root: impl AsRef<std::path::Path>,
    ) -> Result<ScanReport, resource_manager::Error> {
        let manager = ResourceManager::open(database).await?;
        manager.scan_directory(root).await
    }

    fn receive_resource_results(&mut self) {
        while let Ok(result) = self.resource_receiver.try_recv() {
            self.resource_busy = false;
            match result {
                ResourceResult::Folder(Ok(Some((config, added)))) => {
                    self.config = config;
                    if matches!(self.app_state.screen_manager, GameMode::RootList(_)) {
                        self.app_state.screen_manager = GameMode::RootList(RootListScreen::new(
                            self.config.song_search_roots.clone(),
                        ));
                    }
                    self.app_state.resource_status = if added {
                        "Folder added.".to_owned()
                    } else {
                        "Folder is already configured.".to_owned()
                    };
                }
                ResourceResult::Folder(Ok(None)) => {
                    self.app_state.resource_status = "Folder selection cancelled.".to_owned();
                }
                ResourceResult::Scan(Ok(report)) => {
                    for issue in &report.errors {
                        log::error!("{}: {}", issue.path.display(), issue.message);
                    }
                    for issue in &report.warnings {
                        log::warn!("{}: {}", issue.path.display(), issue.message);
                    }
                    self.app_state.resource_status = format!(
                        "Updated: {} charts, {} removed, {} errors, {} warnings.{}{}",
                        report.registered,
                        report.removed,
                        report.errors.len(),
                        report.warnings.len(),
                        if report.traversal_complete {
                            ""
                        } else {
                            " Incomplete scan; no entries removed."
                        },
                        report
                            .errors
                            .first()
                            .map_or_else(String::new, |issue| format!(
                                " {}: {}",
                                issue.path.display(),
                                issue.message
                            ))
                    );
                }
                ResourceResult::Folder(Err(error)) | ResourceResult::Scan(Err(error)) => {
                    log::error!("リソース操作に失敗しました: {error}");
                    self.app_state.resource_status = format!("Error: {error}");
                }
            }
        }
    }
}

impl ApplicationHandler<PlayEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.create_windows(event_loop);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        if let Some(main_window) = self.main_window.as_mut()
            && main_window.window.id() == window_id
        {
            main_window.handle_event(event_loop, &event, &mut self.app_state);
        }
        if let Some(debug_window) = self.debug_window.as_mut()
            && debug_window.window.id() == window_id
        {
            debug_window.handle_event(
                event_loop,
                &event,
                &self.app_state,
                self.main_window
                    .as_ref()
                    .map_or_default(|w| w.window.outer_size()),
            );
        }
        // キーボード入力
        if let WindowEvent::KeyboardInput { event, .. } = event
            && !event.repeat
        {
            if event.state == ElementState::Pressed {
                if self
                    .main_window
                    .as_ref()
                    .is_some_and(|window| window.window.id() == window_id)
                    && let Some(input) = menu_input(event.physical_key)
                {
                    self.handle_menu(input);
                    return;
                }
                let key_event = match event.physical_key {
                    PhysicalKey::Code(KeyCode::F12) => PlayEvent::None,
                    PhysicalKey::Code(KeyCode::KeyS) => PlayEvent::KeyPressed(KeyPressed::Key1),
                    PhysicalKey::Code(KeyCode::KeyD) => PlayEvent::KeyPressed(KeyPressed::Key2),
                    PhysicalKey::Code(KeyCode::KeyF) => PlayEvent::KeyPressed(KeyPressed::Key3),
                    PhysicalKey::Code(KeyCode::Space) => PlayEvent::KeyPressed(KeyPressed::Key4),
                    PhysicalKey::Code(KeyCode::KeyJ) => PlayEvent::KeyPressed(KeyPressed::Key5),
                    PhysicalKey::Code(KeyCode::KeyK) => PlayEvent::KeyPressed(KeyPressed::Key6),
                    PhysicalKey::Code(KeyCode::KeyL) => PlayEvent::KeyPressed(KeyPressed::Key7),
                    PhysicalKey::Code(KeyCode::Semicolon) => {
                        PlayEvent::KeyPressed(KeyPressed::RightScratch)
                    }
                    _ => PlayEvent::None,
                };
                self.user_event(event_loop, key_event);
            } else if event.state == ElementState::Released {
                let key_event = match event.physical_key {
                    PhysicalKey::Code(KeyCode::F12) => {
                        PlayEvent::KeyReleased(KeyReleased::ToggleDebugWindow)
                    }
                    PhysicalKey::Code(KeyCode::KeyS) => PlayEvent::KeyReleased(KeyReleased::Key1),
                    PhysicalKey::Code(KeyCode::KeyD) => PlayEvent::KeyReleased(KeyReleased::Key2),
                    PhysicalKey::Code(KeyCode::KeyF) => PlayEvent::KeyReleased(KeyReleased::Key3),
                    PhysicalKey::Code(KeyCode::Space) => PlayEvent::KeyReleased(KeyReleased::Key4),
                    PhysicalKey::Code(KeyCode::KeyJ) => PlayEvent::KeyReleased(KeyReleased::Key5),
                    PhysicalKey::Code(KeyCode::KeyK) => PlayEvent::KeyReleased(KeyReleased::Key6),
                    PhysicalKey::Code(KeyCode::KeyL) => PlayEvent::KeyReleased(KeyReleased::Key7),
                    PhysicalKey::Code(KeyCode::Semicolon) => {
                        PlayEvent::KeyReleased(KeyReleased::RightScratch)
                    }
                    _ => PlayEvent::None,
                };
                self.user_event(event_loop, key_event);
            }
        }
        // マウス入力(まだ実装しない)
        // ゲームパッド入力(まだ実装しない)
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: PlayEvent) {
        match event {
            PlayEvent::KeyReleased(KeyReleased::ToggleDebugWindow) => self
                .debug_window
                .iter_mut()
                .for_each(|window| window.toggle_visibility()),
            _ => {
                if let Some(play_core) = self.app_state.screen_manager.play_core_mut() {
                    play_core.receive_event(event);
                }
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.receive_resource_results();
        let now = Instant::now();
        if self.main_loop.next_loop_is_came(now) {
            self.app_state.performance.record_loop();
            self.main_loop.update_loop_state(now);
        }
        self.main_window
            .iter_mut()
            .for_each(|window| window.about_to_wait(now));
        self.debug_window
            .iter_mut()
            .for_each(|window| window.about_to_wait(now));

        event_loop.set_control_flow(ControlFlow::WaitUntil(self.main_loop.next_loop_at));
    }
}

fn handle_menu_input(screen: &mut GameMode, menu_sound: Option<&mut MenuSound>, input: MenuInput) {
    if screen.receive_menu_input(input)
        && let Some(sound) = menu_sound
        && let Err(error) = sound.player.play(sound.cursor_move)
    {
        log::error!("メニュー効果音の再生に失敗しました: {error}");
    }
}

fn menu_input(key: PhysicalKey) -> Option<MenuInput> {
    match key {
        PhysicalKey::Code(KeyCode::ArrowUp) => Some(MenuInput::Up),
        PhysicalKey::Code(KeyCode::ArrowDown) => Some(MenuInput::Down),
        PhysicalKey::Code(KeyCode::ArrowRight) => Some(MenuInput::Confirm),
        PhysicalKey::Code(KeyCode::ArrowLeft) => Some(MenuInput::Back),
        PhysicalKey::Code(KeyCode::Escape) => Some(MenuInput::Back),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, path::Path, rc::Rc};

    struct RecordingPlayer(Rc<RefCell<Vec<SoundId>>>);

    impl SoundPlayer for RecordingPlayer {
        fn reserve(&mut self, path: &Path) -> Result<SoundId, SoundPlayerError> {
            assert_eq!(path, Path::new("resources/cursor_move.wav"));
            Ok(SoundId::new(1))
        }

        fn play(&mut self, id: SoundId) -> Result<(), SoundPlayerError> {
            self.0.borrow_mut().push(id);
            Ok(())
        }

        fn dispose(&mut self, _id: SoundId) -> Result<(), SoundPlayerError> {
            Ok(())
        }
    }

    #[test]
    fn cursor_sound_plays_only_when_selection_changes() {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let mut sound = MenuSound::new(RecordingPlayer(Rc::clone(&calls))).unwrap();
        let mut screen = GameMode::default();

        for input in [
            MenuInput::Up,
            MenuInput::Down,
            MenuInput::Down,
            MenuInput::Up,
            MenuInput::Down,
            MenuInput::Confirm,
            MenuInput::Up,
            MenuInput::Back,
        ] {
            handle_menu_input(&mut screen, Some(&mut sound), input);
        }

        assert_eq!(*calls.borrow(), vec![SoundId::new(1); 5]);
        assert!(matches!(screen, GameMode::Title(_)));
    }

    #[test]
    fn arrow_keys_map_to_menu_actions() {
        assert_eq!(
            menu_input(PhysicalKey::Code(KeyCode::ArrowUp)),
            Some(MenuInput::Up)
        );
        assert_eq!(
            menu_input(PhysicalKey::Code(KeyCode::ArrowDown)),
            Some(MenuInput::Down)
        );
        assert_eq!(
            menu_input(PhysicalKey::Code(KeyCode::ArrowRight)),
            Some(MenuInput::Confirm)
        );
        assert_eq!(
            menu_input(PhysicalKey::Code(KeyCode::Escape)),
            Some(MenuInput::Back)
        );
        assert_eq!(
            menu_input(PhysicalKey::Code(KeyCode::ArrowLeft)),
            Some(MenuInput::Back)
        );
    }

    #[test]
    fn config_menu_opens_the_configured_folder_list() {
        let (sender, receiver) = mpsc::channel();
        let root = std::path::PathBuf::from("music");
        let mut app = App {
            main_window: None,
            debug_window: None,
            app_state: AppState {
                screen_manager: GameMode::default(),
                performance: PerformanceCounter::default(),
                resource_status: String::new(),
            },
            main_loop: LoopManager::new(Instant::now(), MAIN_LOOP_PERIOD),
            menu_sound: None,
            config: Config {
                song_search_roots: vec![root.clone()],
            },
            runtime: tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap(),
            resource_sender: sender,
            resource_receiver: receiver,
            resource_busy: false,
        };
        for input in [
            MenuInput::Down,
            MenuInput::Confirm,
            MenuInput::Confirm,
            MenuInput::Down,
            MenuInput::Confirm,
        ] {
            app.handle_menu(input);
        }
        assert!(matches!(
            &app.app_state.screen_manager,
            GameMode::RootList(list) if list.selected() == Some(&root)
        ));
        app.handle_menu(MenuInput::Back);
        assert!(matches!(app.app_state.screen_manager, GameMode::Config(_)));
    }

    #[tokio::test]
    async fn updates_database_for_the_selected_folder() {
        let temp = tempfile::tempdir().unwrap();
        let first = temp.path().join("first");
        let second = temp.path().join("second");
        std::fs::create_dir(&first).unwrap();
        std::fs::create_dir(&second).unwrap();
        std::fs::write(first.join("a.bms"), "#TITLE First\n#BPM 120\n").unwrap();
        std::fs::write(second.join("b.bms"), "#TITLE Second\n#BPM 120\n").unwrap();
        let mut screen = GameMode::RootList(RootListScreen::new(vec![first, second.clone()]));
        screen.receive_menu_input(MenuInput::Down);
        let GameMode::RootList(list) = screen else {
            panic!("expected folder list");
        };
        let database = temp.path().join("songs.sqlite");
        let report = App::scan_database(&database, list.selected().unwrap())
            .await
            .unwrap();
        assert_eq!(report.registered, 1);
        assert!(report.errors.is_empty());
        let manager = ResourceManager::open(&database).await.unwrap();
        let songs = manager.songs().await.unwrap();
        assert_eq!(songs.len(), 1);
        assert_eq!(songs[0].title.as_deref(), Some("Second"));
        assert_eq!(songs[0].root, std::fs::canonicalize(second).unwrap());
    }
}

pub fn main() {
    env_logger::init();
    let event_loop = EventLoop::<PlayEvent>::with_user_event()
        .build()
        .expect("イベントループの作成に失敗しました");
    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop
        .run_app(&mut App::new().expect("設定または非同期処理の初期化に失敗しました"))
        .expect("イベントループの実行に失敗しました");
}
