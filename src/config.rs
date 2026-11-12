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
}

impl Default for AppConfig {
    fn default() -> Self {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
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
}
