use play_core::{
    GameMode, GameObject, GamePlayEvent, JudgeLine, KeyPressed, KeyReleased, PlayCore, TitleScreen,
    TitleSelection,
};
use std::time::Duration;

const KEY_LANE_COUNT: usize = 7;
const LANE_COUNT: usize = KEY_LANE_COUNT + 1;
const LANE_WIDTH: f32 = 0.105;
const LANE_GAP: f32 = 0.005;
const NOTE_APPROACH_SECONDS: f32 = 2.0;
const LANE_TOP: f32 = 0.88;
const JUDGE_LINE_Y: f32 = -0.60;
const NOTE_START_Y: f32 = 0.82;
const NOTE_END_Y: f32 = JUDGE_LINE_Y + 0.04;
const NOTE_HEIGHT: f32 = 0.08;
const KEY_GLOW_HEIGHT: f32 = 0.24;
const KEY_GLOW_LAYERS: usize = 8;
const JUDGEMENT_DISPLAY_TIME: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DrawOption {
    Rectangle {
        destination: Rect,
        color: [f32; 4],
    },
    Image {
        path: &'static str,
        source: ImageRect,
        destination: Rect,
        opacity: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl ImageRect {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

pub struct PlaySkin {
    key_states: [bool; LANE_COUNT],
    judged_at: [Option<Duration>; LANE_COUNT],
}

impl PlaySkin {
    pub fn new() -> Self {
        Self {
            key_states: [false; LANE_COUNT],
            judged_at: [None; LANE_COUNT],
        }
    }

    fn key_index(key: &KeyPressed) -> usize {
        match key {
            KeyPressed::Key1 => 0,
            KeyPressed::Key2 => 1,
            KeyPressed::Key3 => 2,
            KeyPressed::Key4 => 3,
            KeyPressed::Key5 => 4,
            KeyPressed::Key6 => 5,
            KeyPressed::Key7 => 6,
            KeyPressed::RightScratch => 7,
        }
    }

    fn key_index_from_released(key: &KeyReleased) -> Option<usize> {
        match key {
            KeyReleased::Key1 => Some(0),
            KeyReleased::Key2 => Some(1),
            KeyReleased::Key3 => Some(2),
            KeyReleased::Key4 => Some(3),
            KeyReleased::Key5 => Some(4),
            KeyReleased::Key6 => Some(5),
            KeyReleased::Key7 => Some(6),
            KeyReleased::RightScratch => Some(7),
            KeyReleased::ToggleDebugWindow => None,
        }
    }

    pub fn draw_options(&mut self, screen: &mut GameMode) -> Vec<DrawOption> {
        match screen {
            GameMode::Title(title) => draw_title(title),
            GameMode::PlayMenu(_) => draw_play_menu(),
            GameMode::Play(core) => self.draw_options_play(core),
            _ => Vec::new(),
        }
    }
    fn draw_options_play(&mut self, core: &mut PlayCore) -> Vec<DrawOption> {
        let mut events = Vec::new();
        while let Some(event) = core.pop_event() {
            events.push(event);
        }
        // pop_event returns the newest event first; apply changes chronologically.
        for event in events.into_iter().rev() {
            match event {
                GamePlayEvent::KeyPressed(p) => {
                    self.key_states[Self::key_index(&p)] = true;
                }
                GamePlayEvent::KeyReleased(r) => {
                    if let Some(idx) = Self::key_index_from_released(&r) {
                        self.key_states[idx] = false;
                    }
                }
                GamePlayEvent::NoteJudged {
                    lane, pressed_at, ..
                } => {
                    self.judged_at[lane.index()] = Some(pressed_at);
                }
                _ => {}
            }
        }

        let content = core.gameplay_content();
        let mode = content.single7keys_right_scratch();
        let elapsed = content.elapsed();
        let elapsed_seconds = elapsed.as_secs_f32();
        let object_count =
            mode.keys().iter().map(Vec::len).sum::<usize>() + mode.right_scratch().len();
        let glow_count = self.key_states.iter().filter(|&&pressed| pressed).count();
        let mut options =
            Vec::with_capacity(LANE_COUNT + glow_count * KEY_GLOW_LAYERS + object_count + 2);
        options.push(DrawOption::Rectangle {
            destination: Rect::new(-0.47, 0.96, 0.94, 1.92),
            color: [0.06, 0.07, 0.10, 1.0],
        });

        let field_width = LANE_COUNT as f32 * LANE_WIDTH + (LANE_COUNT - 1) as f32 * LANE_GAP;
        let first_lane_x = -field_width / 2.0;

        for lane in 0..LANE_COUNT {
            let lane_x = first_lane_x + lane as f32 * (LANE_WIDTH + LANE_GAP);
            let shade = if lane == KEY_LANE_COUNT {
                0.24
            } else if lane % 2 == 0 {
                0.15
            } else {
                0.19
            };
            options.push(DrawOption::Rectangle {
                destination: Rect::new(lane_x, LANE_TOP, LANE_WIDTH, 1.74),
                color: [shade, shade + 0.02, shade + 0.04, 1.0],
            });
        }

        for (lane, &pressed) in self.key_states.iter().enumerate() {
            if !pressed {
                continue;
            }
            let lane_x = first_lane_x + lane as f32 * (LANE_WIDTH + LANE_GAP);
            for layer in 0..KEY_GLOW_LAYERS {
                let intensity = layer as f32 / KEY_GLOW_LAYERS as f32;
                let height = KEY_GLOW_HEIGHT * (1.0 - intensity);
                options.push(DrawOption::Rectangle {
                    destination: Rect::new(
                        lane_x,
                        JUDGE_LINE_Y - 0.0125 + height / 2.0,
                        LANE_WIDTH,
                        height,
                    ),
                    color: [1.0, 0.3 + intensity * 0.5, 0.15, 0.06 + intensity * 0.18],
                });
            }
        }

        for (lane, object) in mode.objects() {
            let GameObject::Note(note) = object;
            let time_until_hit = note.hit_at.as_secs_f32() - elapsed_seconds;
            if !(0.0..=NOTE_APPROACH_SECONDS).contains(&time_until_hit) {
                continue;
            }

            let progress = 1.0 - time_until_hit / NOTE_APPROACH_SECONDS;
            let lane_x = first_lane_x + lane.index() as f32 * (LANE_WIDTH + LANE_GAP);
            let note_y = NOTE_START_Y + (NOTE_END_Y - NOTE_START_Y) * progress;
            options.push(DrawOption::Image {
                path: "resources/circles.png",
                source: ImageRect::new(0, 0, 80, 80),
                destination: Rect::new(lane_x, note_y, LANE_WIDTH, NOTE_HEIGHT),
                opacity: 1.0,
            });
        }

        options.push(draw_judge_line(mode.judge_line()));

        for (lane, judged_at) in self.judged_at.iter_mut().enumerate() {
            if let Some(pressed_at) = *judged_at {
                if let Some(indicator) = draw_judgement(lane, pressed_at, elapsed) {
                    options.push(indicator);
                } else if elapsed
                    .checked_sub(pressed_at)
                    .is_some_and(|age| age >= JUDGEMENT_DISPLAY_TIME)
                {
                    *judged_at = None;
                }
            }
        }

        options
    }
}

fn draw_title(title: &TitleScreen) -> Vec<DrawOption> {
    let mut options = Vec::new();
    draw_text(&mut options, "WAKAMORE", -0.38, 0.68, 0.016, 0.035);
    for (selection, label, y) in [
        (TitleSelection::PlayDemo, "PLAY DEMO", 0.22),
        (TitleSelection::Menu, "MENU", -0.10),
    ] {
        let color = if title.selected() == selection {
            [0.20, 0.43, 0.58, 1.0]
        } else {
            [0.12, 0.14, 0.20, 1.0]
        };
        options.push(DrawOption::Rectangle {
            destination: Rect::new(-0.56, y + 0.07, 1.12, 0.25),
            color,
        });
        draw_text(&mut options, label, -0.38, y, 0.014, 0.022);
    }
    draw_text(&mut options, "UP DOWN RIGHT", -0.43, -0.55, 0.011, 0.018);
    options
}

fn draw_play_menu() -> Vec<DrawOption> {
    let mut options = Vec::new();
    draw_text(&mut options, "MENU", -0.18, 0.45, 0.016, 0.035);
    options.push(DrawOption::Rectangle {
        destination: Rect::new(-0.56, 0.16, 1.12, 0.25),
        color: [0.20, 0.43, 0.58, 1.0],
    });
    draw_text(&mut options, "CONFIG", -0.24, 0.09, 0.012, 0.024);
    draw_text(&mut options, "LEFT BACK", -0.29, -0.50, 0.011, 0.018);
    options
}

fn draw_text(options: &mut Vec<DrawOption>, text: &str, x: f32, y: f32, width: f32, height: f32) {
    for (column, character) in text.chars().enumerate() {
        for (row, bits) in glyph(character).into_iter().enumerate() {
            for pixel in 0..5 {
                if bits & (1 << (4 - pixel)) != 0 {
                    options.push(DrawOption::Rectangle {
                        destination: Rect::new(
                            x + (column * 6 + pixel) as f32 * width,
                            y - row as f32 * height,
                            width,
                            height,
                        ),
                        color: [0.95, 0.97, 1.0, 1.0],
                    });
                }
            }
        }
    }
}

fn glyph(character: char) -> [u8; 7] {
    match character {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        ' ' => [0; 7],
        _ => panic!("unsupported menu character: {character}"),
    }
}

fn draw_judgement(lane: usize, pressed_at: Duration, elapsed: Duration) -> Option<DrawOption> {
    let age = elapsed.checked_sub(pressed_at)?;
    if age >= JUDGEMENT_DISPLAY_TIME {
        return None;
    }

    let field_width = LANE_COUNT as f32 * LANE_WIDTH + (LANE_COUNT - 1) as f32 * LANE_GAP;
    let lane_x = -field_width / 2.0 + lane as f32 * (LANE_WIDTH + LANE_GAP);
    let opacity = 1.0 - age.as_secs_f32() / JUDGEMENT_DISPLAY_TIME.as_secs_f32();
    Some(DrawOption::Rectangle {
        destination: Rect::new(lane_x, JUDGE_LINE_Y + 0.18, LANE_WIDTH, 0.045),
        color: [0.2, 0.95, 1.0, opacity],
    })
}

fn draw_judge_line(_judge_line: &JudgeLine) -> DrawOption {
    DrawOption::Rectangle {
        destination: Rect::new(-0.44, JUDGE_LINE_Y, 0.88, 0.025),
        color: [0.95, 0.97, 1.0, 1.0],
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DrawOption, JUDGE_LINE_Y, JUDGEMENT_DISPLAY_TIME, LANE_COUNT, LANE_WIDTH, PlaySkin,
        draw_judge_line, draw_judgement,
    };
    use play_core::{
        GameMode, GameObject, GameplayContent, JudgeLine, KeyPressed, KeyReleased, MenuInput, Note,
        PlayCore, PlayEvent, ResultScreen, Single7KeysRightScratch,
    };
    use std::time::Duration;

    fn play_screen(core: PlayCore) -> GameMode {
        GameMode::Play(core)
    }

    fn play_core_mut(screen: &mut GameMode) -> &mut PlayCore {
        let GameMode::Play(core) = screen else {
            panic!("expected play screen");
        };
        core
    }

    #[test]
    fn draw_options_follow_key_and_right_scratch_lanes() {
        let mut keys: [Vec<GameObject>; 7] = std::array::from_fn(|_| Vec::new());
        keys[5].push(GameObject::Note(Note::new(Duration::from_secs(2))));
        let content = GameplayContent::new(Single7KeysRightScratch::new(
            keys,
            vec![GameObject::Note(Note::new(Duration::from_secs(2)))],
        ));
        let core = PlayCore::new(content);
        let options = PlaySkin::new().draw_options(&mut play_screen(core));
        let notes: Vec<_> = options
            .iter()
            .filter_map(|option| match option {
                DrawOption::Image { destination, .. } => Some(destination),
                DrawOption::Rectangle { .. } => None,
            })
            .collect();

        let field_width = 8.0 * 0.105 + 7.0 * 0.005;
        let first_lane_x = -field_width / 2.0;
        let key_note_x = first_lane_x + 5.0 * (0.105 + 0.005);
        let scratch_note_x = first_lane_x + 7.0 * (0.105 + 0.005);
        assert_eq!(notes.len(), 2);
        assert!((notes[0].x - key_note_x).abs() < 0.001);
        assert!((notes[1].x - scratch_note_x).abs() < 0.001);
    }

    #[test]
    fn pressed_lanes_glow_near_judge_line_behind_notes() {
        let mut keys: [Vec<GameObject>; 7] = std::array::from_fn(|_| Vec::new());
        keys[0].push(GameObject::Note(Note::new(Duration::from_secs(2))));
        let core = PlayCore::new(GameplayContent::new(Single7KeysRightScratch::new(
            keys,
            Vec::new(),
        )));
        let mut screen = play_screen(core);
        let mut skin = PlaySkin::new();
        let idle = skin.draw_options(&mut screen);
        play_core_mut(&mut screen).receive_event(PlayEvent::KeyPressed(KeyPressed::Key1));
        play_core_mut(&mut screen).receive_event(PlayEvent::KeyPressed(KeyPressed::RightScratch));
        let pressed = skin.draw_options(&mut screen);

        assert_eq!(pressed[..=LANE_COUNT], idle[..=LANE_COUNT]);
        let note_index = pressed
            .iter()
            .position(|option| matches!(option, DrawOption::Image { .. }))
            .unwrap();
        let glows = &pressed[LANE_COUNT + 1..note_index];
        assert!(!glows.is_empty());
        let first_lane_x = -(8.0 * 0.105 + 7.0 * 0.005) / 2.0;
        let scratch_x = first_lane_x + 7.0 * (0.105 + 0.005);
        for option in glows {
            let DrawOption::Rectangle { destination, color } = option else {
                panic!("glow must be a rectangle");
            };
            assert!(
                (destination.x - first_lane_x).abs() < 0.001
                    || (destination.x - scratch_x).abs() < 0.001
            );
            assert_eq!(destination.width, LANE_WIDTH);
            assert!(destination.y <= JUDGE_LINE_Y + 0.13);
            assert!(destination.y - destination.height >= JUDGE_LINE_Y - 0.15);
            assert!(color[3] > 0.0 && color[3] < 1.0);
        }
        assert_eq!(pressed[note_index..].len(), 2);
        assert_eq!(pressed.last(), Some(&draw_judge_line(&JudgeLine)));

        let held = skin.draw_options(&mut screen);
        assert_eq!(&held[LANE_COUNT + 1..note_index], glows);
        play_core_mut(&mut screen).receive_event(PlayEvent::KeyReleased(KeyReleased::Key1));
        play_core_mut(&mut screen).receive_event(PlayEvent::KeyReleased(KeyReleased::RightScratch));
        let released = skin.draw_options(&mut screen);
        assert_eq!(released.len(), idle.len());
        assert_eq!(released[..=LANE_COUNT], idle[..=LANE_COUNT]);
    }

    #[test]
    fn latest_input_in_a_frame_determines_glow() {
        let core = PlayCore::new(GameplayContent::new(Single7KeysRightScratch::new(
            std::array::from_fn(|_| Vec::new()),
            Vec::new(),
        )));
        let mut screen = play_screen(core);
        let mut skin = PlaySkin::new();
        let idle = skin.draw_options(&mut screen);
        play_core_mut(&mut screen).receive_event(PlayEvent::KeyPressed(KeyPressed::Key2));
        play_core_mut(&mut screen).receive_event(PlayEvent::KeyReleased(KeyReleased::Key2));
        assert_eq!(skin.draw_options(&mut screen), idle);

        play_core_mut(&mut screen).receive_event(PlayEvent::KeyReleased(KeyReleased::Key2));
        play_core_mut(&mut screen).receive_event(PlayEvent::KeyPressed(KeyPressed::Key2));
        play_core_mut(&mut screen).receive_event(PlayEvent::None);
        play_core_mut(&mut screen)
            .receive_event(PlayEvent::KeyReleased(KeyReleased::ToggleDebugWindow));
        assert!(skin.draw_options(&mut screen).len() > idle.len());
    }

    #[test]
    fn judged_note_disappears_while_pressed_lane_glows() {
        let mut keys: [Vec<GameObject>; 7] = std::array::from_fn(|_| Vec::new());
        keys[0].push(GameObject::Note(Note::new(Duration::from_millis(50))));
        let core = PlayCore::new(GameplayContent::new(Single7KeysRightScratch::new(
            keys,
            Vec::new(),
        )));
        let mut screen = play_screen(core);
        let mut skin = PlaySkin::new();
        let idle = skin.draw_options(&mut screen);
        assert!(
            idle.iter()
                .any(|option| matches!(option, DrawOption::Image { .. }))
        );

        play_core_mut(&mut screen).receive_event(PlayEvent::KeyPressed(KeyPressed::Key1));
        let pressed = skin.draw_options(&mut screen);
        assert!(
            !pressed
                .iter()
                .any(|option| matches!(option, DrawOption::Image { .. }))
        );
        assert!(pressed.len() > idle.len());
    }

    #[test]
    fn judgements_appear_on_their_lanes_independently_of_key_glow() {
        let mut keys: [Vec<GameObject>; 7] = std::array::from_fn(|_| Vec::new());
        keys[0].push(GameObject::Note(Note::new(Duration::from_millis(50))));
        let core = PlayCore::new(GameplayContent::new(Single7KeysRightScratch::new(
            keys,
            vec![GameObject::Note(Note::new(Duration::from_millis(50)))],
        )));
        let mut screen = play_screen(core);
        let mut skin = PlaySkin::new();

        play_core_mut(&mut screen).receive_event(PlayEvent::KeyPressed(KeyPressed::Key1));
        play_core_mut(&mut screen).receive_event(PlayEvent::KeyReleased(KeyReleased::Key1));
        play_core_mut(&mut screen).receive_event(PlayEvent::KeyPressed(KeyPressed::RightScratch));
        play_core_mut(&mut screen).receive_event(PlayEvent::KeyReleased(KeyReleased::RightScratch));
        play_core_mut(&mut screen).receive_event(PlayEvent::KeyPressed(KeyPressed::Key2));
        play_core_mut(&mut screen).receive_event(PlayEvent::KeyReleased(KeyReleased::Key2));
        let options = skin.draw_options(&mut screen);

        let indicators: Vec<_> = options
            .iter()
            .filter_map(|option| match option {
                DrawOption::Rectangle { destination, color } if color[..3] == [0.2, 0.95, 1.0] => {
                    Some(destination)
                }
                _ => None,
            })
            .collect();
        assert_eq!(indicators.len(), 2);
        let first_lane_x = -(8.0 * 0.105 + 7.0 * 0.005) / 2.0;
        assert!((indicators[0].x - first_lane_x).abs() < 0.001);
        assert!((indicators[1].x - (first_lane_x + 7.0 * (0.105 + 0.005))).abs() < 0.001);
        assert!(skin.key_states.iter().all(|pressed| !pressed));
        assert!(skin.judged_at[1].is_none());
    }

    #[test]
    fn draw_options_are_empty_for_non_play_screens() {
        let mut screen = GameMode::Result(ResultScreen);
        assert!(PlaySkin::new().draw_options(&mut screen).is_empty());
    }

    #[test]
    fn title_draws_both_choices_and_highlights_the_selection() {
        let mut screen = GameMode::default();
        let mut skin = PlaySkin::new();
        let first = skin.draw_options(&mut screen);
        screen.receive_menu_input(MenuInput::Down);
        let second = skin.draw_options(&mut screen);
        let highlighted = |options: &[DrawOption]| {
            options
                .iter()
                .filter_map(|option| match option {
                    DrawOption::Rectangle { destination, color }
                        if *color == [0.20, 0.43, 0.58, 1.0] =>
                    {
                        Some(destination.y)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(highlighted(&first).len(), 1);
        assert_eq!(highlighted(&second).len(), 1);
        assert!(highlighted(&first)[0] > highlighted(&second)[0]);
        assert!(first.len() > 2);
        screen.receive_menu_input(MenuInput::Confirm);
        assert!(!skin.draw_options(&mut screen).is_empty());
    }

    #[test]
    fn judgement_indicator_fades_and_expires() {
        let pressed_at = Duration::from_secs(1);
        let initial = draw_judgement(0, pressed_at, pressed_at).unwrap();
        let halfway =
            draw_judgement(0, pressed_at, pressed_at + JUDGEMENT_DISPLAY_TIME / 2).unwrap();
        let DrawOption::Rectangle { color: initial, .. } = initial else {
            panic!("expected judgement rectangle");
        };
        let DrawOption::Rectangle { color: halfway, .. } = halfway else {
            panic!("expected judgement rectangle");
        };
        assert_eq!(initial[3], 1.0);
        assert!((halfway[3] - 0.5).abs() < 0.001);
        assert_eq!(
            draw_judgement(0, pressed_at, pressed_at + JUDGEMENT_DISPLAY_TIME),
            None
        );
        assert_eq!(draw_judgement(0, pressed_at, Duration::ZERO), None);
    }
}
