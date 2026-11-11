use std::path::Path;
use super::entry::FileItem;
use crate::config::SortBy;

pub fn read_directory(dir: &Path, show_hidden: bool) -> Vec<FileItem> {
    let mut items = Vec::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return items,
    };

    for entry in entries.flatten() {
        if let Some(item) = FileItem::from_path(&entry.path()) {
            if !show_hidden && item.is_hidden {
                continue;
            }
            items.push(item);
        }
    }

    items
}

pub fn sort_items(items: &mut [FileItem], sort_by: SortBy, ascending: bool) {
    items.sort_by(|a, b| {
        // Folders always come first
        if a.is_dir != b.is_dir {
            return b.is_dir.cmp(&a.is_dir);
        }

        let ordering = match sort_by {
            SortBy::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortBy::Date => a.modified.cmp(&b.modified),
            SortBy::Size => a.size.cmp(&b.size),
            SortBy::Type => {
                let cat_a = (a.category.display_name(), &a.extension);
                let cat_b = (b.category.display_name(), &b.extension);
                cat_a.cmp(&cat_b)
            }
        };

        if ascending {
            ordering
        } else {
            ordering.reverse()
        }
    });
}
