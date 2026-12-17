use std::collections::HashMap;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    List,
    Grid,
    Columns,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortBy {
    Name,
    Date,
    Size,
    Type,
}

impl SortBy {
    pub fn label(self) -> &'static str {
        match self {
            SortBy::Name => "Nombre",
            SortBy::Date => "Fecha",
            SortBy::Size => "Tamaño",
            SortBy::Type => "Tipo",
        }
    }

    pub fn default_ascending(self) -> bool {
        match self {
            SortBy::Name => true,  // A -> Z
            SortBy::Date => false, // Más recientes primero
            SortBy::Size => false, // Más grandes primero
            SortBy::Type => true,  // A -> Z
        }
    }

    pub fn direction_description(self, ascending: bool) -> &'static str {
        match (self, ascending) {
            (SortBy::Name, true) => "A - Z",
            (SortBy::Name, false) => "Z - A",
            (SortBy::Date, true) => "Más antiguos",
            (SortBy::Date, false) => "Más recientes",
            (SortBy::Size, true) => "Menor a mayor",
            (SortBy::Size, false) => "Mayor a menor",
            (SortBy::Type, true) => "A - Z",
            (SortBy::Type, false) => "Z - A",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SidebarSectionsConfig {
    pub favorites_open: bool,
    pub tree_open: bool,
    pub cloud_open: bool,
    pub disks_open: bool,
    pub locations_open: bool,
    pub tags_open: bool,
}

impl Default for SidebarSectionsConfig {
    fn default() -> Self {
        Self {
            favorites_open: true,
            tree_open: true,
            cloud_open: true,
            disks_open: true,
            locations_open: true,
            tags_open: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListColumnWidths {
    pub name: f32,
    pub size: f32,
    pub date: f32,
    pub kind: f32,
}

impl ListColumnWidths {
    pub const NAME_MIN: f32 = 120.0;
    pub const NAME_MAX: f32 = 1600.0;
    pub const SIZE_MIN: f32 = 64.0;
    pub const SIZE_MAX: f32 = 360.0;
    pub const DATE_MIN: f32 = 90.0;
    pub const DATE_MAX: f32 = 420.0;
    pub const KIND_MIN: f32 = 70.0;
    pub const KIND_MAX: f32 = 420.0;

    pub fn clamp_in_place(&mut self) {
        self.name = self.name.clamp(Self::NAME_MIN, Self::NAME_MAX);
        self.size = self.size.clamp(Self::SIZE_MIN, Self::SIZE_MAX);
        self.date = self.date.clamp(Self::DATE_MIN, Self::DATE_MAX);
        self.kind = self.kind.clamp(Self::KIND_MIN, Self::KIND_MAX);
    }

    pub fn total_width(&self) -> f32 {
        self.name + self.size + self.date + self.kind
    }
}

impl Default for ListColumnWidths {
    fn default() -> Self {
        Self {
            name: 420.0,
            size: 95.0,
            date: 145.0,
            kind: 120.0,
        }
    }
}

pub const COLUMN_VIEW_MIN_WIDTH: f32 = 150.0;
pub const COLUMN_VIEW_MAX_WIDTH: f32 = 900.0;
pub const COLUMN_VIEW_DEFAULT_WIDTH: f32 = 270.0;

fn default_column_view_width() -> f32 {
    COLUMN_VIEW_DEFAULT_WIDTH
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreset {
    AdwaitaDark,
    CatppuccinMocha,
    Nord,
    TokyoNight,
    Dracula,
    OledBlack,
}

impl ThemePreset {
    pub const ALL: [ThemePreset; 6] = [
        ThemePreset::AdwaitaDark,
        ThemePreset::CatppuccinMocha,
        ThemePreset::Nord,
        ThemePreset::TokyoNight,
        ThemePreset::Dracula,
        ThemePreset::OledBlack,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemePreset::AdwaitaDark => "Libadwaita Oscuro",
            ThemePreset::CatppuccinMocha => "Catppuccin Mocha",
            ThemePreset::Nord => "Nord",
            ThemePreset::TokyoNight => "Tokyo Night",
            ThemePreset::Dracula => "Dracula",
            ThemePreset::OledBlack => "Negro OLED",
        }
    }

    /// Returns `(panel_fill, window_fill, tab_bar_bg, default_accent, default_tab_active)`.
    pub fn palette(self) -> ([u8; 3], [u8; 3], [u8; 3], [u8; 3], [u8; 3]) {
        match self {
            ThemePreset::AdwaitaDark => (
                [30, 30, 30],
                [38, 38, 38],
                [24, 24, 24],
                [53, 132, 228],
                [46, 46, 46],
            ),
            ThemePreset::CatppuccinMocha => (
                [30, 30, 46],
                [24, 24, 37],
                [17, 17, 27],
                [137, 180, 250],
                [49, 50, 68],
            ),
            ThemePreset::Nord => (
                [46, 52, 64],
                [59, 66, 82],
                [36, 41, 51],
                [136, 192, 208],
                [67, 76, 94],
            ),
            ThemePreset::TokyoNight => (
                [26, 27, 38],
                [31, 35, 53],
                [20, 21, 30],
                [122, 162, 247],
                [41, 46, 66],
            ),
            ThemePreset::Dracula => (
                [40, 42, 54],
                [52, 55, 70],
                [33, 34, 44],
                [189, 147, 249],
                [68, 71, 90],
            ),
            ThemePreset::OledBlack => (
                [8, 8, 10],
                [16, 16, 20],
                [4, 4, 6],
                [53, 132, 228],
                [28, 28, 34],
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabShape {
    Attached,
    Pill,
    Square,
}

impl TabShape {
    pub const ALL: [TabShape; 3] = [TabShape::Attached, TabShape::Pill, TabShape::Square];

    pub fn label(self) -> &'static str {
        match self {
            TabShape::Attached => "Clásica",
            TabShape::Pill => "Píldora",
            TabShape::Square => "Recta",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabIndicatorPosition {
    Top,
    Bottom,
    Left,
    Right,
    None,
}

impl TabIndicatorPosition {
    pub const ALL: [TabIndicatorPosition; 5] = [
        TabIndicatorPosition::Top,
        TabIndicatorPosition::Bottom,
        TabIndicatorPosition::Left,
        TabIndicatorPosition::Right,
        TabIndicatorPosition::None,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TabIndicatorPosition::Top => "Arriba",
            TabIndicatorPosition::Bottom => "Abajo",
            TabIndicatorPosition::Left => "Izquierda",
            TabIndicatorPosition::Right => "Derecha",
            TabIndicatorPosition::None => "Ninguno",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceConfig {
    pub theme_preset: ThemePreset,
    pub accent_rgb: [u8; 3],
    pub tab_shape: TabShape,
    pub tab_radius: f32,
    pub tab_active_rgb: [u8; 3],
    pub tab_indicator: TabIndicatorPosition,
    pub ui_radius: f32,
    pub font_family: Option<String>,
    pub font_size: f32,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        let (_, _, _, accent, tab_active) = ThemePreset::AdwaitaDark.palette();
        Self {
            theme_preset: ThemePreset::AdwaitaDark,
            accent_rgb: accent,
            tab_shape: TabShape::Attached,
            tab_radius: 7.0,
            tab_active_rgb: tab_active,
            tab_indicator: TabIndicatorPosition::Top,
            ui_radius: 7.0,
            font_family: None,
            font_size: 13.5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub current_path: PathBuf,
    pub favorites: Vec<PathBuf>,
    pub view_mode: ViewMode,
    pub sort_by: SortBy,
    pub sort_ascending: bool,
    pub show_hidden: bool,
    pub sidebar_width: f32,
    pub grid_icon_size: f32,
    #[serde(default)]
    pub sidebar_sections: SidebarSectionsConfig,
    #[serde(default)]
    pub list_column_widths: ListColumnWidths,
    #[serde(default = "default_column_view_width")]
    pub column_view_width: f32,
    #[serde(default)]
    pub custom_folder_icons: HashMap<PathBuf, String>,
    #[serde(default)]
    pub icon_theme: Option<String>,
    #[serde(default)]
    pub appearance: AppearanceConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        let home = dirs::home_dir().unwrap_or_else(crate::fs::platform::default_root_path);
        let mut favorites = Vec::new();

        if let Some(h) = dirs::home_dir() {
            favorites.push(h);
        }
        if let Some(d) = dirs::download_dir() {
            favorites.push(d);
        }
        if let Some(doc) = dirs::document_dir() {
            favorites.push(doc);
        }
        if let Some(pic) = dirs::picture_dir() {
            favorites.push(pic);
        }
        if let Some(vid) = dirs::video_dir() {
            favorites.push(vid);
        }
        if let Some(mus) = dirs::audio_dir() {
            favorites.push(mus);
        }

        Self {
            current_path: home,
            favorites,
            view_mode: ViewMode::Columns, // Default to columns
            sort_by: SortBy::Name,
            sort_ascending: true,
            show_hidden: false,
            sidebar_width: 210.0,
            grid_icon_size: 130.0,
            sidebar_sections: SidebarSectionsConfig::default(),
            list_column_widths: ListColumnWidths::default(),
            column_view_width: COLUMN_VIEW_DEFAULT_WIDTH,
            custom_folder_icons: HashMap::new(),
            icon_theme: None,
            appearance: AppearanceConfig::default(),
        }
    }
}

impl AppConfig {
    pub fn load() -> Self {
        let config_file = Self::config_file_path();
        if config_file.exists() {
            if let Ok(content) = std::fs::read_to_string(&config_file) {
                if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&content) {
                    if cfg.grid_icon_size < 100.0 {
                        cfg.grid_icon_size = 130.0;
                    }
                    cfg.list_column_widths.clamp_in_place();
                    cfg.column_view_width = cfg
                        .column_view_width
                        .clamp(COLUMN_VIEW_MIN_WIDTH, COLUMN_VIEW_MAX_WIDTH);
                    return cfg;
                }
            }
        }
        let default_cfg = AppConfig::default();
        default_cfg.save();
        default_cfg
    }

    pub fn save(&self) {
        let config_file = Self::config_file_path();
        if let Some(parent) = config_file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(&config_file, json);
        }
    }

    fn config_file_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        let new_path = base.join("rocofile").join("config.json");
        if !new_path.exists() {
            let old_path = base.join("explorer").join("config.json");
            if old_path.exists() {
                let _ = std::fs::create_dir_all(base.join("rocofile"));
                let _ = std::fs::copy(&old_path, &new_path);
            }
        }
        new_path
    }

    pub fn add_favorite(&mut self, path: PathBuf) {
        if !self.favorites.contains(&path) {
            self.favorites.push(path);
            self.save();
        }
    }

    pub fn remove_favorite(&mut self, path: &PathBuf) {
        self.favorites.retain(|p| p != path);
        self.save();
    }

    pub fn set_custom_folder_icon(&mut self, path: PathBuf, icon: Option<String>) {
        match icon {
            Some(ic) if !ic.trim().is_empty() => {
                self.custom_folder_icons.insert(path, ic.trim().to_string());
            }
            _ => {
                self.custom_folder_icons.remove(&path);
            }
        }
        self.save();
    }

    pub fn rename_custom_folder_icon(&mut self, old_path: &PathBuf, new_path: PathBuf) {
        if let Some(icon) = self.custom_folder_icons.remove(old_path) {
            self.custom_folder_icons.insert(new_path, icon);
            self.save();
        }
    }

    pub fn apply_sort_selection(&mut self, sort_by: SortBy) {
        if self.sort_by == sort_by {
            self.sort_ascending = !self.sort_ascending;
        } else {
            self.sort_by = sort_by;
            self.sort_ascending = sort_by.default_ascending();
        }
    }

    pub fn flip_sort_direction(&mut self) {
        self.sort_ascending = !self.sort_ascending;
    }

    pub fn set_sort(&mut self, sort_by: SortBy) {
        self.apply_sort_selection(sort_by);
        self.save();
    }

    pub fn toggle_sort_direction(&mut self) {
        self.flip_sort_direction();
        self.save();
    }
}
