pub trait PlayChart: PlayChartMetaData + PlayChartWarnings {}

pub trait PlayChartMetaData {
    fn title(&self) -> Option<&str>;

    fn sub_title(&self) -> Option<&str>;

    fn artist(&self) -> Option<&str>;

    fn sub_artist(&self) -> Option<&str>;

    fn genre(&self) -> Option<&str>;
}
pub trait PlayChartWarnings {
    fn warnings(&self) -> &[String];
}
