use play_core::{GameObject, JudgeLine, PlayCore};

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

pub struct PlaySkin;

impl PlaySkin {
    pub fn new() -> Self {
        Self
    }

    pub fn draw_options(&self, core: &mut PlayCore) -> Vec<DrawOption> {
        let content = core.gameplay_content();
        let mode = content.single7keys_right_scratch();
        let elapsed_seconds = content.elapsed().as_secs_f32();
        let object_count =
            mode.keys().iter().map(Vec::len).sum::<usize>() + mode.right_scratch().len();
        let mut options = Vec::with_capacity(LANE_COUNT + object_count + 2);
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

        options
    }
}

fn draw_judge_line(_judge_line: &JudgeLine) -> DrawOption {
    DrawOption::Rectangle {
        destination: Rect::new(-0.44, JUDGE_LINE_Y, 0.88, 0.025),
        color: [0.95, 0.97, 1.0, 1.0],
    }
}

#[cfg(test)]
mod tests {
    use super::{DrawOption, PlaySkin};
    use play_core::{GameObject, GameplayContent, Note, PlayCore, Single7KeysRightScratch};
    use std::time::Duration;

    #[test]
    fn draw_options_follow_key_and_right_scratch_lanes() {
        let mut keys: [Vec<GameObject>; 7] = std::array::from_fn(|_| Vec::new());
        keys[5].push(GameObject::Note(Note::new(Duration::from_secs(2))));
        let content = GameplayContent::new(Single7KeysRightScratch::new(
            keys,
            vec![GameObject::Note(Note::new(Duration::from_secs(2)))],
        ));
        let mut core = PlayCore::new(content);
        let options = PlaySkin::new().draw_options(&mut core);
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
}
