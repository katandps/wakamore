pub trait PlayChart: PlayChartMetaData + PlayChartWarnings {}

pub trait PlayChartMetaData {
    fn title(&self) -> Option<&str>;

    fn sub_title(&self) -> Option<&str>;

    fn artist(&self) -> Option<&str>;

    fn sub_artist(&self) -> Option<&str>;

    fn genre(&self) -> Option<&str>;

    fn timeline(&self) -> &impl Timeline;
}
pub trait PlayChartWarnings {
    fn warnings(&self) -> &[String];
}

pub enum TimelineEvent {
    Note(Note),
    BarLine(BarLine),
}

pub trait Timeline {
    fn timeline(&self) -> &[TimelineEvent];
}

pub struct FakeTimeline();
impl Timeline for FakeTimeline {
    fn timeline(&self) -> &[TimelineEvent] {
        &[]
    }
}

// 単ノート
pub struct Note {
    pub timestamp: f64,
}

// 小節線
pub struct BarLine {
    pub timestamp: f64,
}
