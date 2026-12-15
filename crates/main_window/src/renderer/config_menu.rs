use play_core::{ConfigSelection, GameMode};

pub(super) fn draw(ui: &mut egui::Ui, screen: &GameMode, status: &str) {
    egui::CentralPanel::default().show(ui, |ui| {
        match screen {
            GameMode::Config(config) => {
                ui.heading("CONFIG");
                ui.add_space(12.0);
                menu_label(
                    ui,
                    config.selected() == ConfigSelection::AddFolder,
                    "Add song folder",
                );
                menu_label(
                    ui,
                    config.selected() == ConfigSelection::Folders,
                    "Song folders",
                );
            }
            GameMode::RootList(roots) => {
                ui.heading("SONG FOLDERS");
                ui.label("Select a folder and press Right to update the database.");
                if roots.roots().is_empty() {
                    ui.label("No song folders configured.");
                }
                egui::ScrollArea::both()
                    .max_height((ui.available_height() - 70.0).max(0.0))
                    .show(ui, |ui| {
                        for (index, root) in roots.roots().iter().enumerate() {
                            let response = menu_label(
                                ui,
                                roots.selected_index() == Some(index),
                                &root.to_string_lossy(),
                            );
                            if roots.selected_index() == Some(index) {
                                response.scroll_to_me(None);
                            }
                        }
                    });
            }
            _ => {}
        }
        ui.separator();
        ui.label(status);
        ui.label("Up / Down: select   Right: confirm   Left: back");
    });
}

fn menu_label(ui: &mut egui::Ui, selected: bool, text: &str) -> egui::Response {
    let text = egui::RichText::new(text);
    let text = if selected {
        text.color(egui::Color32::WHITE)
            .background_color(egui::Color32::from_rgb(35, 90, 130))
    } else {
        text
    };
    ui.label(text)
}

pub(super) fn configure_system_font(context: &egui::Context) {
    let mut database = fontdb::Database::new();
    database.load_system_fonts();
    let families = [
        fontdb::Family::Name("Yu Gothic"),
        fontdb::Family::Name("Meiryo"),
        fontdb::Family::Name("Noto Sans CJK JP"),
        fontdb::Family::Name("Noto Sans JP"),
        fontdb::Family::Name("Hiragino Sans"),
    ];
    let Some(id) = database.query(&fontdb::Query {
        families: &families,
        ..Default::default()
    }) else {
        log::warn!("日本語フォントが見つからないため、一部のフォルダーパスを表示できません");
        return;
    };
    let Some((bytes, index)) = database.with_face_data(id, |bytes, index| (bytes.to_vec(), index))
    else {
        log::warn!("システムフォントを読み込めません");
        return;
    };
    let mut font = egui::FontData::from_owned(bytes);
    font.index = index;
    let mut definitions = egui::FontDefinitions::default();
    definitions
        .font_data
        .insert("system_cjk".to_owned(), font.into());
    definitions
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "system_cjk".to_owned());
    context.set_fonts(definitions);
}

#[cfg(test)]
mod tests {
    use super::*;
    use play_core::RootListScreen;

    #[test]
    fn folder_screen_includes_paths_and_status() {
        let context = egui::Context::default();
        let screen = GameMode::RootList(RootListScreen::new(vec!["音楽".into()]));
        let mut output = context.run_ui(egui::RawInput::default(), |ui| {
            draw(ui, &screen, "Updated: 3 charts");
        });
        let texts: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.job.text.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts.contains(&"音楽"));
        assert!(texts.contains(&"Updated: 3 charts"));
        output.textures_delta.clear();
    }
}
