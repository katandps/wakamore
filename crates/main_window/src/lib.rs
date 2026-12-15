mod renderer;

use crate::renderer::{
    Color, GameRenderer, Rect,
    image::{ImageDestination, ImageDrawOptions, ImageSource},
    rectangle::RectangleDrawOptions,
};
use loop_manager::LoopManager;
use play_core::AppState;
use play_skin::{DrawOption, PlaySkin};
use std::time::Instant;
use winit::window::Window;
use winit::{event::WindowEvent, event_loop::ActiveEventLoop};

const GAME_WINDOW_TITLE: &str = "wakamore: game";

pub struct MainWindow {
    pub window: &'static Window,
    renderer: GameRenderer,
    skin: PlaySkin,
    render_loop: LoopManager,
}

impl MainWindow {
    pub async fn initialize(event_loop: &ActiveEventLoop, render_loop: LoopManager) -> Self {
        let game_window: &'static Window = Box::leak(Box::new(
            event_loop
                .create_window(Window::default_attributes().with_title(GAME_WINDOW_TITLE))
                .expect("ゲームウィンドウの作成に失敗しました"),
        ));
        let game_renderer = GameRenderer::new(game_window).await;

        MainWindow {
            window: game_window,
            renderer: game_renderer,
            skin: PlaySkin::new(),
            render_loop,
        }
    }

    pub fn handle_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        event: &WindowEvent,
        app_state: &mut AppState,
    ) {
        if matches!(
            app_state.screen_manager,
            play_core::GameMode::Config(_) | play_core::GameMode::RootList(_)
        ) {
            self.renderer.handle_window_event(self.window, event);
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => self.renderer.resize(*size),
            WindowEvent::RedrawRequested => self.handle_redraw_requested(app_state),
            _ => (),
        }
    }

    fn handle_redraw_requested(&mut self, app_state: &mut AppState) {
        let now = Instant::now();
        if self.render_loop.next_loop_is_came(now) {
            let options = self.skin.draw_options(&mut app_state.screen_manager);
            let rendered = if let Some(mut frame) = self.renderer.begin_frame() {
                for option in &options {
                    match option {
                        DrawOption::Image {
                            path,
                            source,
                            destination,
                            opacity,
                        } => frame.draw_image(&ImageDrawOptions::new(
                            ImageSource::new(
                                path,
                                Rect::new(source.x, source.y, source.width, source.height),
                            ),
                            ImageDestination::new(
                                Rect::new(
                                    destination.x,
                                    destination.y,
                                    destination.width,
                                    destination.height,
                                ),
                                *opacity,
                            ),
                        )),
                        DrawOption::Rectangle { destination, color } => {
                            frame.draw_rectangle(&RectangleDrawOptions::new(
                                Rect::new(
                                    destination.x,
                                    destination.y,
                                    destination.width,
                                    destination.height,
                                ),
                                Color::new(color[0], color[1], color[2], color[3]),
                            ));
                        }
                    }
                }
                frame.end_frame(&app_state.screen_manager, &app_state.resource_status)
            } else {
                false
            };
            if rendered {
                app_state.performance.record_render();
            }
            self.render_loop.update_loop_state(now);
        }
    }

    pub fn about_to_wait(&mut self, now: Instant) {
        if self.render_loop.next_loop_is_came(now) {
            self.window.request_redraw();
        }
    }
}
