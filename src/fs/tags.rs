use std::collections::HashMap;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TagDefinition {
    pub id: String,
    pub name: String,
    pub color: [u8; 3], // RGB [0..255]
}

impl TagDefinition {
    pub fn new(id: impl Into<String>, name: impl Into<String>, color: [u8; 3]) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            color,
        }
    }

    pub fn to_egui_color(&self) -> egui::Color32 {
        egui::Color32::from_rgb(self.color[0], self.color[1], self.color[2])
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagsData {
    pub definitions: Vec<TagDefinition>,
    /// Map of canonical path string -> list of tag IDs
    pub assignments: HashMap<String, Vec<String>>,
}

impl Default for TagsData {
    fn default() -> Self {
        Self {
            definitions: vec![
                TagDefinition::new("red", "Rojo", [255, 69, 58]),
                TagDefinition::new("orange", "Naranja", [255, 159, 10]),
                TagDefinition::new("yellow", "Amarillo", [255, 214, 10]),
                TagDefinition::new("green", "Verde", [48, 209, 88]),
                TagDefinition::new("blue", "Azul", [10, 132, 255]),
                TagDefinition::new("purple", "Morado", [191, 90, 242]),
                TagDefinition::new("gray", "Gris", [142, 142, 147]),
            ],
            assignments: HashMap::new(),
        }
    }
}

pub struct TagManager {
    pub data: TagsData,
    config_path: PathBuf,
}

impl TagManager {
    pub fn new() -> Self {
        let base_dir = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        let config_dir = base_dir.join("rocofile");
        let _ = std::fs::create_dir_all(&config_dir);
        let config_path = config_dir.join("tags.json");
        if !config_path.exists() {
            let old_path = base_dir.join("explorer").join("tags.json");
            if old_path.exists() {
                let _ = std::fs::copy(&old_path, &config_path);
            }
        }

        let data = if config_path.exists() {
            match std::fs::read_to_string(&config_path) {
                Ok(content) => serde_json::from_str::<TagsData>(&content).unwrap_or_default(),
                Err(_) => TagsData::default(),
            }
        } else {
            let def = TagsData::default();
            let _ = std::fs::write(&config_path, serde_json::to_string_pretty(&def).unwrap_or_default());
            def
        };

        Self { data, config_path }
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_string_pretty(&self.data) {
            let _ = std::fs::write(&self.config_path, json);
        }
    }

    fn path_key(path: &Path) -> String {
        path.canonicalize()
            .unwrap_or_else(|_| path.to_path_buf())
            .to_string_lossy()
            .to_string()
    }

    pub fn get_tags_for_path(&self, path: &Path) -> Vec<TagDefinition> {
        let key = Self::path_key(path);
        let tag_ids = match self.data.assignments.get(&key) {
            Some(ids) => ids,
            None => return Vec::new(),
        };

        tag_ids
            .iter()
            .filter_map(|id| self.data.definitions.iter().find(|d| &d.id == id).cloned())
            .collect()
    }

    pub fn has_tag(&self, path: &Path, tag_id: &str) -> bool {
        let key = Self::path_key(path);
        self.data
            .assignments
            .get(&key)
            .map(|ids| ids.iter().any(|id| id == tag_id))
            .unwrap_or(false)
    }

    pub fn toggle_tag(&mut self, path: &Path, tag_id: &str) {
        let key = Self::path_key(path);
        let entry = self.data.assignments.entry(key).or_default();
        if let Some(pos) = entry.iter().position(|id| id == tag_id) {
            entry.remove(pos);
        } else {
            entry.push(tag_id.to_string());
        }
        self.save();
    }

    pub fn remove_all_tags_for_path(&mut self, path: &Path) {
        let key = Self::path_key(path);
        self.data.assignments.remove(&key);
        self.save();
    }

    pub fn add_tag_definition(&mut self, name: &str, color: [u8; 3]) -> String {
        let id = format!(
            "{}-{}",
            name.to_lowercase()
                .chars()
                .filter(|c| c.is_alphanumeric())
                .collect::<String>(),
            chrono::Local::now().timestamp_subsec_millis()
        );
        self.data.definitions.push(TagDefinition::new(&id, name, color));
        self.save();
        id
    }

    pub fn update_tag_definition(&mut self, id: &str, name: &str, color: [u8; 3]) {
        if let Some(def) = self.data.definitions.iter_mut().find(|d| d.id == id) {
            def.name = name.to_string();
            def.color = color;
            self.save();
        }
    }

    pub fn delete_tag_definition(&mut self, id: &str) {
        self.data.definitions.retain(|d| d.id != id);
        for tags in self.data.assignments.values_mut() {
            tags.retain(|t_id| t_id != id);
        }
        self.save();
    }

    pub fn get_tagged_file_paths(&self, tag_id: &str) -> Vec<PathBuf> {
        self.data
            .assignments
            .iter()
            .filter(|(_, ids)| ids.iter().any(|id| id == tag_id))
            .map(|(path_str, _)| PathBuf::from(path_str))
            .filter(|p| p.exists())
            .collect()
    }
}
