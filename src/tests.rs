#[cfg(test)]
mod tests {
    use std::io::Write;
    use crate::fs::operations::{copy_recursively, create_folder, get_unique_path, rename_path};
    use crate::fs::watcher::DirWatcher;
    use crate::renderer_3d::loaders::stl::load_stl;

    #[test]
    fn test_load_ascii_stl() {
        let temp_dir = std::env::temp_dir();
        let file_path = temp_dir.join("test_cube.stl");
        {
            let mut file = std::fs::File::create(&file_path).unwrap();
            writeln!(file, "solid cube").unwrap();
            writeln!(file, "  facet normal 0 0 1").unwrap();
            writeln!(file, "    outer loop").unwrap();
            writeln!(file, "      vertex 0 0 10").unwrap();
            writeln!(file, "      vertex 10 0 10").unwrap();
            writeln!(file, "      vertex 10 10 10").unwrap();
            writeln!(file, "    endloop").unwrap();
            writeln!(file, "  endfacet").unwrap();
            writeln!(file, "endsolid cube").unwrap();
        }

        let mesh = load_stl(&file_path).expect("Failed to load stl");
        assert_eq!(mesh.triangles.len(), 1);
        assert_eq!(mesh.vertices.len(), 3);
        let _ = std::fs::remove_file(file_path);
    }

    #[test]
    fn test_render_pdf_page() {
        let pdf_path = std::path::Path::new("/tmp/sample_unit.pdf");
        if pdf_path.exists() {
            let res = crate::ui::quicklook::pdf_viewer::render_pdf_page(pdf_path, 1);
            assert!(res.is_ok(), "PDF render failed: {:?}", res.err());
            let (page, color_img) = res.unwrap();
            assert_eq!(page, 1);
            assert!(color_img.width() > 0);
            assert!(color_img.height() > 0);
        }
    }

    #[test]
    fn test_get_unique_path() {
        let temp = std::env::temp_dir().join("rocofile_test_unique");
        let _ = std::fs::create_dir_all(&temp);

        let file1 = temp.join("documento.txt");
        std::fs::write(&file1, "hola").unwrap();

        let unique1 = get_unique_path(&file1);
        assert_eq!(unique1.file_name().unwrap(), "documento (copia).txt");

        std::fs::write(&unique1, "hola 2").unwrap();
        let unique2 = get_unique_path(&file1);
        assert_eq!(unique2.file_name().unwrap(), "documento (copia 2).txt");

        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn test_file_operations_create_copy_rename() {
        let temp = std::env::temp_dir().join("rocofile_test_ops");
        let _ = std::fs::create_dir_all(&temp);

        // Test create folder
        let created_dir = create_folder(&temp, "MiCarpeta").unwrap();
        assert!(created_dir.exists() && created_dir.is_dir());

        // Test file copy
        let file_src = temp.join("original.txt");
        std::fs::write(&file_src, "test content").unwrap();

        let file_dst = created_dir.join("copia.txt");
        copy_recursively(&file_src, &file_dst).unwrap();
        assert!(file_dst.exists());
        assert_eq!(std::fs::read_to_string(&file_dst).unwrap(), "test content");

        // Test rename
        let renamed = rename_path(&file_dst, "renombrado.txt").unwrap();
        assert!(!file_dst.exists());
        assert!(renamed.exists());

        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn test_dir_watcher() {
        let temp = std::env::temp_dir().join("rocofile_test_watcher");
        let _ = std::fs::create_dir_all(&temp);

        let mut watcher = DirWatcher::new();
        watcher.watch(&temp);

        // Initially no changes
        assert!(!watcher.poll_changes());

        // Create a file in watched directory
        let new_file = temp.join("notify_test.txt");
        std::fs::write(&new_file, "data").unwrap();

        // Give inotify a moment to notify
        std::thread::sleep(std::time::Duration::from_millis(150));
        assert!(watcher.poll_changes());

        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn test_drive_manager_detect() {
        let (cloud, disks) = crate::fs::drives::DriveManager::detect();
        // Disks should detect at least the system disk
        assert!(!disks.is_empty(), "Should detect at least one disk");
        // Check that any detected item has a name
        for d in &disks {
            assert!(!d.name.is_empty());
        }
        for c in &cloud {
            assert!(!c.name.is_empty());
        }
    }

    #[test]
    fn test_tab_state_and_titles() {
        use crate::config::ViewMode;
        use crate::ui::tab_bar::TabState;
        use std::path::PathBuf;

        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let tab1 = TabState::new(1, home.clone(), ViewMode::List);
        assert_eq!(tab1.title(), "Inicio");

        let custom_dir = PathBuf::from("/tmp");
        let tab2 = TabState::new(2, custom_dir, ViewMode::Grid);
        assert_eq!(tab2.title(), "tmp");

        let mut tab3 = TabState::new(3, PathBuf::from("/tmp"), ViewMode::Columns);
        tab3.active_tag_filter = Some("Trabajo".to_string());
        assert_eq!(tab3.title(), "🏷 Trabajo");
    }
}
