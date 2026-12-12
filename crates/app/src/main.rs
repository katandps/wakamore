use debug_window::DebugWindow;
use loop_manager::LoopManager;
use main_window::MainWindow;
use play_core::AppState;
use play_core::GameMode;
use play_core::MenuInput;
use play_core::PerformanceCounter;
use play_core::{KeyPressed, KeyReleased, PlayEvent};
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

pub struct App {
    main_window: Option<MainWindow>,
    debug_window: Option<DebugWindow>,
    app_state: AppState,
    main_loop: LoopManager,
}

impl App {
    fn new() -> Self {
        Self {
            main_window: None,
            debug_window: None,
            app_state: AppState {
                screen_manager: GameMode::default(),
                performance: PerformanceCounter::default(),
            },
            main_loop: LoopManager::new(Instant::now(), MAIN_LOOP_PERIOD),
        }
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
                    self.app_state.screen_manager.receive_menu_input(input);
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

fn menu_input(key: PhysicalKey) -> Option<MenuInput> {
    match key {
        PhysicalKey::Code(KeyCode::ArrowUp) => Some(MenuInput::Up),
        PhysicalKey::Code(KeyCode::ArrowDown) => Some(MenuInput::Down),
        PhysicalKey::Code(KeyCode::ArrowRight) => Some(MenuInput::Confirm),
        PhysicalKey::Code(KeyCode::Escape) => Some(MenuInput::Back),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(menu_input(PhysicalKey::Code(KeyCode::ArrowLeft)), None);
    }
}

pub fn main() {
    env_logger::init();
    let event_loop = EventLoop::<PlayEvent>::with_user_event()
        .build()
        .expect("イベントループの作成に失敗しました");
    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop
        .run_app(&mut App::new())
        .expect("イベントループの実行に失敗しました");
}
