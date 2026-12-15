use crate::{GameMode, PlayCore};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuInput {
    Up,
    Down,
    Confirm,
    Back,
}

pub struct Menu<T> {
    items: Vec<T>,
    selected_index: usize,
}

impl<T> Menu<T> {
    pub fn new(items: impl IntoIterator<Item = T>) -> Self {
        Self {
            items: items.into_iter().collect(),
            selected_index: 0,
        }
    }

    pub fn items(&self) -> &[T] {
        &self.items
    }

    pub fn selected(&self) -> Option<&T> {
        self.items.get(self.selected_index)
    }

    /// Returns whether the selection changed.
    pub fn receive_input(&mut self, input: MenuInput) -> bool {
        let next_index = match input {
            MenuInput::Up if !self.items.is_empty() => {
                if self.selected_index == 0 {
                    self.items.len() - 1
                } else {
                    self.selected_index - 1
                }
            }
            MenuInput::Down if !self.items.is_empty() => {
                if self.selected_index + 1 == self.items.len() {
                    0
                } else {
                    self.selected_index + 1
                }
            }
            MenuInput::Up | MenuInput::Down | MenuInput::Confirm | MenuInput::Back => return false,
        };
        let changed = self.selected_index != next_index;
        self.selected_index = next_index;
        changed
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TitleSelection {
    #[default]
    PlayDemo,
    Menu,
}

pub struct TitleScreen {
    menu: Menu<TitleSelection>,
}

impl Default for TitleScreen {
    fn default() -> Self {
        Self {
            menu: Menu::new([TitleSelection::PlayDemo, TitleSelection::Menu]),
        }
    }
}

impl TitleScreen {
    pub fn selected(&self) -> TitleSelection {
        *self
            .menu
            .selected()
            .expect("title menu must contain a selection")
    }
}

#[derive(Default)]
pub struct PlayMenuScreen;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigSelection {
    AddFolder,
    Folders,
}

pub struct ConfigScreen {
    menu: Menu<ConfigSelection>,
}

impl Default for ConfigScreen {
    fn default() -> Self {
        Self {
            menu: Menu::new([ConfigSelection::AddFolder, ConfigSelection::Folders]),
        }
    }
}

impl ConfigScreen {
    pub fn selected(&self) -> ConfigSelection {
        *self.menu.selected().expect("config menu must not be empty")
    }
}

pub struct RootListScreen {
    menu: Menu<PathBuf>,
}

impl RootListScreen {
    pub fn new(roots: Vec<PathBuf>) -> Self {
        Self {
            menu: Menu::new(roots),
        }
    }

    pub fn roots(&self) -> &[PathBuf] {
        self.menu.items()
    }

    pub fn selected(&self) -> Option<&PathBuf> {
        self.menu.selected()
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.menu.selected().map(|_| self.menu.selected_index)
    }
}

impl GameMode {
    /// Returns whether the menu cursor moved.
    pub fn receive_menu_input(&mut self, input: MenuInput) -> bool {
        match self {
            Self::Title(screen) => match input {
                MenuInput::Up | MenuInput::Down => screen.menu.receive_input(input),
                MenuInput::Confirm => {
                    *self = match screen.selected() {
                        TitleSelection::PlayDemo => Self::Play(PlayCore::default()),
                        TitleSelection::Menu => Self::PlayMenu(PlayMenuScreen),
                    };
                    false
                }
                MenuInput::Back => false,
            },
            Self::PlayMenu(_) if input == MenuInput::Back => {
                *self = Self::Title(TitleScreen::default());
                false
            }
            Self::PlayMenu(_) if input == MenuInput::Confirm => {
                *self = Self::Config(ConfigScreen::default());
                false
            }
            Self::Config(screen) => match input {
                MenuInput::Up | MenuInput::Down => screen.menu.receive_input(input),
                MenuInput::Back => {
                    *self = Self::PlayMenu(PlayMenuScreen);
                    false
                }
                MenuInput::Confirm => false,
            },
            Self::RootList(screen) => match input {
                MenuInput::Up | MenuInput::Down => screen.menu.receive_input(input),
                MenuInput::Back => {
                    *self = Self::Config(ConfigScreen::default());
                    false
                }
                MenuInput::Confirm => false,
            },
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ConfigSelection, Menu, MenuInput, RootListScreen};
    use crate::GameMode;
    use std::path::PathBuf;

    #[test]
    fn selection_wraps_in_both_directions() {
        let mut menu = Menu::new(["first", "second", "third"]);

        assert!(menu.receive_input(MenuInput::Up));
        assert_eq!(menu.selected(), Some(&"third"));
        assert!(menu.receive_input(MenuInput::Down));
        assert_eq!(menu.selected(), Some(&"first"));
        assert!(menu.receive_input(MenuInput::Down));
        assert_eq!(menu.selected(), Some(&"second"));
    }

    #[test]
    fn empty_menu_and_non_navigation_inputs_do_not_change_selection() {
        let mut menu: Menu<()> = Menu::new([]);
        assert!(!menu.receive_input(MenuInput::Up));
        assert!(!menu.receive_input(MenuInput::Down));
        assert!(!menu.receive_input(MenuInput::Confirm));
        assert!(!menu.receive_input(MenuInput::Back));
        assert_eq!(menu.selected(), None);
    }

    #[test]
    fn config_navigation_and_folder_selection_return_to_parent() {
        let mut mode = GameMode::default();
        mode.receive_menu_input(MenuInput::Down);
        mode.receive_menu_input(MenuInput::Confirm);
        mode.receive_menu_input(MenuInput::Confirm);
        assert!(
            matches!(&mode, GameMode::Config(screen) if screen.selected() == ConfigSelection::AddFolder)
        );
        mode.receive_menu_input(MenuInput::Down);
        assert!(
            matches!(&mode, GameMode::Config(screen) if screen.selected() == ConfigSelection::Folders)
        );

        mode = GameMode::RootList(RootListScreen::new(vec![
            PathBuf::from("a"),
            PathBuf::from("b"),
        ]));
        mode.receive_menu_input(MenuInput::Down);
        assert!(
            matches!(&mode, GameMode::RootList(screen) if screen.selected() == Some(&PathBuf::from("b")))
        );
        mode.receive_menu_input(MenuInput::Back);
        assert!(matches!(&mode, GameMode::Config(_)));
        mode.receive_menu_input(MenuInput::Back);
        assert!(matches!(&mode, GameMode::PlayMenu(_)));
        mode.receive_menu_input(MenuInput::Back);
        assert!(matches!(&mode, GameMode::Title(_)));
    }
}
