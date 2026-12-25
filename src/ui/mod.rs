pub mod discover;
pub mod downloads;
pub mod favorites;
pub mod history;
pub mod settings;
pub mod sidebar;
pub mod widgets;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavPage {
    Discover,
    Downloads,
    History,
    Favorites,
    Settings,
}
