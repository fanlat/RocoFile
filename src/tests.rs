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

        let home = dirs::home_dir().unwrap_or_else(crate::fs::platform::default_root_path);
        let tab1 = TabState::new(1, home.clone(), ViewMode::List);
        assert_eq!(tab1.title(), "Inicio");

        let custom_dir = PathBuf::from("/tmp");
        let tab2 = TabState::new(2, custom_dir, ViewMode::Grid);
        assert_eq!(tab2.title(), "tmp");

        let mut tab3 = TabState::new(3, PathBuf::from("/tmp"), ViewMode::Columns);
        tab3.active_tag_filter = Some("Trabajo".to_string());
        assert_eq!(tab3.title(), "🏷 Trabajo");
    }

    #[test]
    fn test_app_icon_embedded_and_decodable() {
        let icon = crate::load_app_icon_data().expect("Embedded app icon should decode cleanly");
        assert_eq!(icon.width, 256);
        assert_eq!(icon.height, 256);
        assert_eq!(icon.rgba.len(), (256 * 256 * 4) as usize);
    }

    #[test]
    fn test_sort_items_name_and_date_both_directions() {
        use chrono::{Local, TimeZone};
        use std::path::PathBuf;
        use crate::config::SortBy;
        use crate::fs::entry::{FileCategory, FileItem};
        use crate::fs::scanner::sort_items;

        let make_item = |name: &str, is_dir: bool, timestamp: i64| FileItem {
            path: PathBuf::from(format!("/tmp/{}", name)),
            name: name.to_string(),
            is_dir,
            _is_symlink: false,
            size: 100,
            modified: Some(Local.timestamp_opt(timestamp, 0).unwrap()),
            category: if is_dir { FileCategory::Folder } else { FileCategory::Text },
            extension: if is_dir { String::new() } else { "txt".to_string() },
            is_hidden: false,
            cloud_status: crate::fs::cloud::CloudStatus::None,
        };

        let mut items = vec![
            make_item("zebra.txt", false, 1_700_000_200),
            make_item("alpha.txt", false, 1_700_000_100),
            make_item("Beta.txt", false, 1_700_000_300),
            make_item("z_folder", true, 1_700_000_050),
            make_item("a_folder", true, 1_700_000_400),
        ];

        // Alphabetical A -> Z (folders always first)
        sort_items(&mut items, SortBy::Name, true);
        let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["a_folder", "z_folder", "alpha.txt", "Beta.txt", "zebra.txt"]);

        // Alphabetical Z -> A (folders always first)
        sort_items(&mut items, SortBy::Name, false);
        let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["z_folder", "a_folder", "zebra.txt", "Beta.txt", "alpha.txt"]);

        // Date ascending (oldest -> newest, folders always first)
        sort_items(&mut items, SortBy::Date, true);
        let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["z_folder", "a_folder", "alpha.txt", "zebra.txt", "Beta.txt"]);

        // Date descending (newest -> oldest, folders always first)
        sort_items(&mut items, SortBy::Date, false);
        let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["a_folder", "z_folder", "Beta.txt", "zebra.txt", "alpha.txt"]);
    }

    #[test]
    fn test_sort_config_toggle_and_switch() {
        use crate::config::{AppConfig, SortBy};

        let mut cfg = AppConfig::default();
        assert_eq!(cfg.sort_by, SortBy::Name);
        assert!(cfg.sort_ascending);

        // Clicking Name again flips to Z -> A
        cfg.apply_sort_selection(SortBy::Name);
        assert_eq!(cfg.sort_by, SortBy::Name);
        assert!(!cfg.sort_ascending);

        // Switching to Date defaults to newest first (descending)
        cfg.apply_sort_selection(SortBy::Date);
        assert_eq!(cfg.sort_by, SortBy::Date);
        assert!(!cfg.sort_ascending);

        // Clicking Date again flips to oldest first (ascending)
        cfg.apply_sort_selection(SortBy::Date);
        assert_eq!(cfg.sort_by, SortBy::Date);
        assert!(cfg.sort_ascending);

        // Toggle direction flips back to newest first
        cfg.flip_sort_direction();
        assert!(!cfg.sort_ascending);
    }

    #[test]
    fn test_date_grouping_windows_explorer_buckets() {
        use chrono::{Local, NaiveDate, TimeZone};
        use std::path::PathBuf;
        use crate::config::SortBy;
        use crate::fs::entry::{FileCategory, FileItem};
        use crate::fs::scanner::{group_items_by_date_with_today, sort_items_with_today, DateGroup};

        // Friday, 20 Nov 2026
        let today = NaiveDate::from_ymd_opt(2026, 11, 20).unwrap();

        let make_dated = |name: &str, is_dir: bool, y: i32, m: u32, d: u32| {
            let dt = Local.with_ymd_and_hms(y, m, d, 12, 0, 0).unwrap();
            FileItem {
                path: PathBuf::from(format!("/tmp/{}", name)),
                name: name.to_string(),
                is_dir,
                _is_symlink: false,
                size: 10,
                modified: Some(dt),
                category: if is_dir { FileCategory::Folder } else { FileCategory::Text },
                extension: if is_dir { String::new() } else { "txt".to_string() },
                is_hidden: false,
                cloud_status: crate::fs::cloud::CloudStatus::None,
            }
        };

        assert_eq!(DateGroup::from_date(NaiveDate::from_ymd_opt(2026, 11, 20).unwrap(), today).label(), "Hoy");
        assert_eq!(DateGroup::from_date(NaiveDate::from_ymd_opt(2026, 11, 19).unwrap(), today).label(), "Ayer");
        assert_eq!(DateGroup::from_date(NaiveDate::from_ymd_opt(2026, 11, 16).unwrap(), today).label(), "Esta semana");
        assert_eq!(DateGroup::from_date(NaiveDate::from_ymd_opt(2026, 11, 5).unwrap(), today).label(), "Este mes");
        assert_eq!(DateGroup::from_date(NaiveDate::from_ymd_opt(2026, 10, 28).unwrap(), today).label(), "Octubre 2026");
        assert_eq!(DateGroup::from_date(NaiveDate::from_ymd_opt(2025, 12, 15).unwrap(), today).label(), "Diciembre 2025");

        let mut items = vec![
            make_dated("viejo.txt", false, 2025, 12, 15),
            make_dated("octubre.txt", false, 2026, 10, 20),
            make_dated("este_mes.txt", false, 2026, 11, 5),
            make_dated("semana.txt", false, 2026, 11, 17),
            make_dated("ayer.txt", false, 2026, 11, 19),
            make_dated("hoy_archivo.txt", false, 2026, 11, 20),
            make_dated("hoy_carpeta", true, 2026, 11, 20),
        ];

        // Descending (newest first): Hoy -> Ayer -> Esta semana -> Este mes -> Octubre 2026 -> Diciembre 2025
        sort_items_with_today(&mut items, SortBy::Date, false, today);
        let groups = group_items_by_date_with_today(&items, today);
        let labels: Vec<String> = groups.iter().map(|(g, _)| g.label()).collect();
        assert_eq!(
            labels,
            vec!["Hoy", "Ayer", "Esta semana", "Este mes", "Octubre 2026", "Diciembre 2025"]
        );
        // Inside "Hoy", folder comes before file
        let today_names: Vec<&str> = groups[0].1.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(today_names, vec!["hoy_carpeta", "hoy_archivo.txt"]);

        // Ascending (oldest first): Diciembre 2025 -> Octubre 2026 -> Este mes -> Esta semana -> Ayer -> Hoy
        sort_items_with_today(&mut items, SortBy::Date, true, today);
        let groups_asc = group_items_by_date_with_today(&items, today);
        let labels_asc: Vec<String> = groups_asc.iter().map(|(g, _)| g.label()).collect();
        assert_eq!(
            labels_asc,
            vec!["Diciembre 2025", "Octubre 2026", "Este mes", "Esta semana", "Ayer", "Hoy"]
        );
    }

    #[test]
    fn test_os_dnd_uri_encoding_and_mime_detection() {
        use std::path::{Path, PathBuf};
        use crate::os_dnd::{
            format_gnome_clipboard_files, format_gnome_copied_files, format_uri_list,
            image_mime_for_path, path_to_file_uri,
        };

        let uri = path_to_file_uri(Path::new("/home/gustavo/Imágenes/mi foto #1.png"));
        assert_eq!(uri, "file:///home/gustavo/Im%C3%A1genes/mi%20foto%20%231.png");

        let list = format_uri_list(&[PathBuf::from("/tmp/a b.png"), PathBuf::from("/tmp/c.jpg")]);
        assert_eq!(list, "file:///tmp/a%20b.png\r\nfile:///tmp/c.jpg\r\n");

        let gnome = format_gnome_copied_files(&[PathBuf::from("/tmp/a b.png")]);
        assert_eq!(gnome, "copy\nfile:///tmp/a%20b.png");

        let gnome_cut = format_gnome_clipboard_files(&[PathBuf::from("/tmp/a b.png")], true);
        assert_eq!(gnome_cut, "cut\nfile:///tmp/a%20b.png");

        assert_eq!(image_mime_for_path(Path::new("photo.PNG")), Some("image/png"));
        assert_eq!(image_mime_for_path(Path::new("photo.jpeg")), Some("image/jpeg"));
        assert_eq!(image_mime_for_path(Path::new("doc.pdf")), None);
    }

    #[test]
    fn test_drag_icon_surface_rendering() {
        use std::path::Path;
        use crate::os_dnd::build_drag_icon_argb8888;

        // Thumbnail image drag icon
        let thumb = egui::ColorImage::new([16, 16], vec![egui::Color32::from_rgb(255, 140, 40); 256]);
        let (w, h, bytes) = build_drag_icon_argb8888(Some(&thumb), Path::new("/tmp/cat.png"), false);
        assert_eq!((w, h), (88, 88));
        assert_eq!(bytes.len(), (w * h * 4) as usize);
        assert!(bytes.iter().any(|&b| b != 0));

        // Folder drag icon
        let (fw, fh, fbytes) = build_drag_icon_argb8888(None, Path::new("/tmp/carpeta"), true);
        assert_eq!((fw, fh), (88, 88));
        assert_eq!(fbytes.len(), (fw * fh * 4) as usize);
        assert!(fbytes.iter().any(|&b| b != 0));

        // Regular file drag icon
        let (dw, dh, dbytes) = build_drag_icon_argb8888(None, Path::new("/tmp/doc.pdf"), false);
        assert_eq!((dw, dh), (88, 88));
        assert_eq!(dbytes.len(), (dw * dh * 4) as usize);
        assert!(dbytes.iter().any(|&b| b != 0));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn test_system_icon_theme_resolution_and_svg_rasterization() {
        use crate::ui::system_icons::{rasterize_icon, SystemIconTheme};

        // Test with Papirus-Dark if installed on the system, else Adwaita/default
        let theme = if std::path::Path::new("/usr/share/icons/Papirus-Dark/index.theme").exists() {
            SystemIconTheme::from_theme_name("Papirus-Dark".to_string())
        } else {
            SystemIconTheme::new()
        };

        let folder_path = theme
            .resolve_icon_path(&["folder", "inode-directory"])
            .expect("Should resolve a folder icon from the system icon theme");
        let folder_img = rasterize_icon(&folder_path)
            .expect("Should rasterize resolved folder icon cleanly");
        assert!(folder_img.width() > 0 && folder_img.height() > 0);

        let pdf_path = theme
            .resolve_icon_path(&["application-pdf", "x-office-document"])
            .expect("Should resolve a PDF icon from the system icon theme");
        let pdf_img = rasterize_icon(&pdf_path)
            .expect("Should rasterize resolved PDF icon cleanly");
        assert!(pdf_img.width() > 0 && pdf_img.height() > 0);
    }

    #[test]
    fn test_archive_detection_stem_and_zip_extraction() {
        use std::io::Write;
        use std::path::Path;
        use crate::fs::operations::{archive_stem, extract_archive, is_extractable_archive};

        assert!(is_extractable_archive(Path::new("fotos.zip")));
        assert!(is_extractable_archive(Path::new("backup.tar.gz")));
        assert!(is_extractable_archive(Path::new("datos.tar.xz")));
        assert!(is_extractable_archive(Path::new("archivo.7z")));
        assert!(is_extractable_archive(Path::new("archivo.rar")));
        assert!(!is_extractable_archive(Path::new("imagen.png")));

        assert_eq!(archive_stem(Path::new("/tmp/backup.tar.gz")), "backup");
        assert_eq!(archive_stem(Path::new("/tmp/datos.tar.zst")), "datos");
        assert_eq!(archive_stem(Path::new("/tmp/fotos.zip")), "fotos");

        // Create a real temporary ZIP file and test both ExtractToFolder and ExtractHere
        let temp = std::env::temp_dir().join("rocofile_test_extract");
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp).unwrap();

        let zip_path = temp.join("paquete.zip");
        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zip_writer = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            zip_writer.start_file("saludo.txt", options).unwrap();
            zip_writer.write_all(b"hola rocofile").unwrap();
            zip_writer.start_file("sub/nota.txt", options).unwrap();
            zip_writer.write_all(b"dentro de subcarpeta").unwrap();
            zip_writer.finish().unwrap();
        }

        // Extract into subfolder ("paquete/")
        let folder_dest = extract_archive(&zip_path, true).expect("Extract to folder should succeed");
        assert_eq!(folder_dest.file_name().unwrap(), "paquete");
        assert_eq!(
            std::fs::read_to_string(folder_dest.join("saludo.txt")).unwrap(),
            "hola rocofile"
        );
        assert_eq!(
            std::fs::read_to_string(folder_dest.join("sub/nota.txt")).unwrap(),
            "dentro de subcarpeta"
        );

        // Extract directly here (parent dir)
        let here_dest = extract_archive(&zip_path, false).expect("Extract here should succeed");
        assert_eq!(here_dest, temp);
        assert_eq!(
            std::fs::read_to_string(temp.join("saludo.txt")).unwrap(),
            "hola rocofile"
        );

        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn test_tab_state_multi_selection_and_select_all() {
        use std::collections::HashSet;
        use std::path::PathBuf;
        use crate::config::ViewMode;
        use crate::fs::entry::{FileCategory, FileItem};
        use crate::ui::tab_bar::TabState;

        let make_item = |name: &str| FileItem {
            path: PathBuf::from(format!("/tmp/sel/{}", name)),
            name: name.to_string(),
            is_dir: false,
            _is_symlink: false,
            size: 42,
            modified: None,
            category: FileCategory::Text,
            extension: "txt".to_string(),
            is_hidden: false,
            cloud_status: crate::fs::cloud::CloudStatus::None,
        };

        let items = vec![
            make_item("a.txt"),
            make_item("b.txt"),
            make_item("c.txt"),
            make_item("d.txt"),
        ];

        let mut tab = TabState::new(1, PathBuf::from("/tmp/sel"), ViewMode::List);
        assert_eq!(tab.selected_count(), 0);

        // Select All (Ctrl+A)
        let count = tab.select_all(&items);
        assert_eq!(count, 4);
        assert_eq!(tab.selected_count(), 4);
        assert_eq!(
            tab.selected_paths_in_order(&items),
            vec![
                items[0].path.clone(),
                items[1].path.clone(),
                items[2].path.clone(),
                items[3].path.clone(),
            ]
        );

        // Toggle off item[1] (Ctrl+Click)
        tab.toggle_select(items[1].clone(), &items);
        assert_eq!(tab.selected_count(), 3);
        assert!(!tab.is_selected(&items[1].path));

        // Single select item[0], then range select to item[2] (Shift+Click)
        tab.select_single(items[0].clone());
        assert_eq!(tab.selected_count(), 1);
        tab.select_range(&items, &items[2], false);
        assert_eq!(tab.selected_count(), 3);
        assert!(tab.is_selected(&items[0].path));
        assert!(tab.is_selected(&items[1].path));
        assert!(tab.is_selected(&items[2].path));
        assert!(!tab.is_selected(&items[3].path));

        // Prune selection when a file disappears
        let valid: HashSet<PathBuf> = [items[0].path.clone(), items[2].path.clone()].into_iter().collect();
        tab.prune_selection(&valid);
        assert_eq!(tab.selected_count(), 2);
        assert!(!tab.is_selected(&items[1].path));

        // Clear selection (Escape / empty space click)
        tab.clear_selection();
        assert_eq!(tab.selected_count(), 0);
        assert!(tab.selected_item.is_none());
    }

    #[test]
    fn test_clipboard_uri_parsing_and_self_containment_guard() {
        use std::path::{Path, PathBuf};
        use crate::fs::operations::{
            file_uri_to_path, is_same_or_descendant, parse_clipboard_file_uris, ClipboardMode,
        };
        use crate::os_dnd::format_uri_list;

        let original = vec![
            PathBuf::from("/home/gustavo/Imágenes/mi foto #1.png"),
            PathBuf::from("/tmp/archivo con espacios.txt"),
        ];
        let uri_list = format_uri_list(&original);
        let (mode, parsed) = parse_clipboard_file_uris(&uri_list).expect("Should parse uri-list");
        assert_eq!(mode, ClipboardMode::Copy);
        assert_eq!(parsed, original);

        let gnome_cut = "cut\nfile:///tmp/uno.txt\nfile:///tmp/dos%20final.txt\n";
        let (cut_mode, cut_paths) =
            parse_clipboard_file_uris(gnome_cut).expect("Should parse gnome cut clipboard");
        assert_eq!(cut_mode, ClipboardMode::Cut);
        assert_eq!(
            cut_paths,
            vec![
                PathBuf::from("/tmp/uno.txt"),
                PathBuf::from("/tmp/dos final.txt"),
            ]
        );

        assert_eq!(
            file_uri_to_path("file://localhost/tmp/test%20file.txt"),
            Some(PathBuf::from("/tmp/test file.txt"))
        );
        assert_eq!(parse_clipboard_file_uris("plain text not a uri"), None);

        // Self-containment guard prevents recursive copy/move into self
        assert!(is_same_or_descendant(Path::new("/tmp/a"), Path::new("/tmp/a")));
        assert!(is_same_or_descendant(Path::new("/tmp/a"), Path::new("/tmp/a/sub/deep")));
        assert!(!is_same_or_descendant(Path::new("/tmp/a"), Path::new("/tmp/ab")));
        assert!(!is_same_or_descendant(Path::new("/tmp/a"), Path::new("/tmp")));
    }

    #[test]
    fn test_tail_first_breadcrumbs_prioritize_deepest_segments() {
        use crate::ui::topbar::compute_visible_breadcrumb_start;

        // Segments: ["/", "home", "gustavo", "Descargas", "carpetaXXX"]
        let widths = [24.0, 52.0, 68.0, 82.0, 90.0];
        let sep = 14.0;
        let overflow = 44.0;

        // Plenty of width -> show all from index 0, no hidden prefix
        assert_eq!(
            compute_visible_breadcrumb_start(&widths, sep, overflow, 500.0),
            (0, false)
        );

        // Medium width (250px): avail after overflow = 206px -> fits "Descargas" (82) + sep (14) + "carpetaXXX" (90) = 186px
        assert_eq!(
            compute_visible_breadcrumb_start(&widths, sep, overflow, 250.0),
            (3, true)
        );

        // Very narrow width (150px): always keeps at least the current folder (index 4)
        assert_eq!(
            compute_visible_breadcrumb_start(&widths, sep, overflow, 150.0),
            (4, true)
        );
    }

    #[test]
    fn test_folder_tree_state_and_accordion_config_defaults() {
        use crate::config::AppConfig;
        use crate::ui::sidebar::FolderTreeState;

        let temp = std::env::temp_dir().join("rocofile_test_tree");
        let _ = std::fs::remove_dir_all(&temp);
        let sub_b = temp.join("Beta");
        let sub_a = temp.join("alpha");
        let sub_hidden = temp.join(".oculto");
        let deep = sub_a.join("profundo");
        std::fs::create_dir_all(&sub_b).unwrap();
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir_all(&sub_hidden).unwrap();
        std::fs::write(temp.join("archivo.txt"), "ignorar").unwrap();

        let mut tree = FolderTreeState::new();
        let visible = tree.get_subdirs(&temp, false);
        let names: Vec<String> = visible
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["alpha", "Beta"]);

        // Switching show_hidden invalidates cache and reveals dotfiles
        tree.sync_with_current_path(&deep, true);
        assert!(tree.expanded.contains(&sub_a));
        let with_hidden = tree.get_subdirs(&temp, true);
        assert!(with_hidden.iter().any(|p| p.file_name().unwrap() == ".oculto"));

        // Backward compatibility: config JSON without `sidebar_sections` loads with all open
        let legacy_json = r#"{
            "current_path": "/tmp",
            "favorites": [],
            "view_mode": "Columns",
            "sort_by": "Name",
            "sort_ascending": true,
            "show_hidden": false,
            "sidebar_width": 210.0,
            "grid_icon_size": 130.0
        }"#;
        let parsed: AppConfig = serde_json::from_str(legacy_json).expect("Should load legacy config");
        assert!(parsed.sidebar_sections.favorites_open);
        assert!(parsed.sidebar_sections.tree_open);
        assert!(parsed.sidebar_sections.tags_open);

        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn test_roco_easter_egg_unlock_and_toggle() {
        use crate::ui::easter_egg::{LogoClickOutcome, RocoEasterEgg};

        let mut egg = RocoEasterEgg::new();
        assert!(!egg.active);

        let origin = egui::pos2(24.0, 24.0);
        // Clicks 1-2: silent wiggle
        assert!(matches!(egg.register_logo_click(origin), LogoClickOutcome::None));
        assert!(matches!(egg.register_logo_click(origin), LogoClickOutcome::None));
        // Clicks 3-6: progressive playful hints
        assert!(matches!(egg.register_logo_click(origin), LogoClickOutcome::Hint(_)));
        assert!(matches!(egg.register_logo_click(origin), LogoClickOutcome::Hint(_)));
        assert!(matches!(egg.register_logo_click(origin), LogoClickOutcome::Hint(_)));
        assert!(matches!(egg.register_logo_click(origin), LogoClickOutcome::Hint(_)));
        assert!(!egg.active);

        // Click 7: activates Modo Roco!
        assert!(matches!(egg.register_logo_click(origin), LogoClickOutcome::Activated));
        assert!(egg.active);

        // Clicking again while active tucks Roco back away
        assert!(matches!(egg.register_logo_click(origin), LogoClickOutcome::Deactivated));
        assert!(!egg.active);
    }

    #[test]
    fn test_rename_initial_selection_and_copy_slice() {
        use crate::ui::dialogs::{rename_initial_selection_end, selected_or_full_text};
        use egui::text::{CCursor, CCursorRange};

        // Regular files select stem before last dot
        assert_eq!(rename_initial_selection_end("documento.pdf", false), 9);
        assert_eq!(rename_initial_selection_end("mi.foto.final.png", false), 13);
        assert_eq!(rename_initial_selection_end("canción.mp3", false), 7);

        // Folders, extensionless files, and dotfiles select entire name
        assert_eq!(rename_initial_selection_end("mi.carpeta.v2", true), 13);
        assert_eq!(rename_initial_selection_end("README", false), 6);
        assert_eq!(rename_initial_selection_end(".gitignore", false), 10);
        assert_eq!(rename_initial_selection_end("archivo.", false), 8);

        // Copying selected slice vs full text fallback (including multibyte UTF-8)
        let name = "informe_año_2026.pdf";
        let range = CCursorRange::two(CCursor::new(8), CCursor::new(16));
        assert_eq!(selected_or_full_text(name, Some(range)), "año_2026");

        let empty_caret = CCursorRange::one(CCursor::new(5));
        assert_eq!(selected_or_full_text(name, Some(empty_caret)), name);
        assert_eq!(selected_or_full_text(name, None), name);
    }

    #[test]
    fn test_column_width_config_defaults_clamping_and_legacy_compat() {
        use crate::config::{
            AppConfig, ListColumnWidths, COLUMN_VIEW_DEFAULT_WIDTH, COLUMN_VIEW_MAX_WIDTH,
            COLUMN_VIEW_MIN_WIDTH,
        };

        let mut widths = ListColumnWidths {
            name: 10.0,
            size: 9999.0,
            date: -5.0,
            kind: 5000.0,
        };
        widths.clamp_in_place();
        assert_eq!(widths.name, ListColumnWidths::NAME_MIN);
        assert_eq!(widths.size, ListColumnWidths::SIZE_MAX);
        assert_eq!(widths.date, ListColumnWidths::DATE_MIN);
        assert_eq!(widths.kind, ListColumnWidths::KIND_MAX);

        // Legacy config JSON without column widths loads cleanly with defaults
        let legacy_json = r#"{
            "current_path": "/tmp",
            "favorites": [],
            "view_mode": "List",
            "sort_by": "Name",
            "sort_ascending": true,
            "show_hidden": false,
            "sidebar_width": 210.0,
            "grid_icon_size": 130.0
        }"#;
        let parsed: AppConfig =
            serde_json::from_str(legacy_json).expect("Should load legacy config");
        assert_eq!(parsed.list_column_widths, ListColumnWidths::default());
        assert_eq!(parsed.column_view_width, COLUMN_VIEW_DEFAULT_WIDTH);
        assert!(parsed.column_view_width >= COLUMN_VIEW_MIN_WIDTH);
        assert!(parsed.column_view_width <= COLUMN_VIEW_MAX_WIDTH);
    }

    #[test]
    fn test_context_menu_closes_when_clicking_outside_or_escape() {
        use crate::ui::context_menu::should_close_context_menu;
        use egui::{pos2, Rect};

        let menu_rect = Rect::from_min_max(pos2(100.0, 100.0), pos2(335.0, 420.0));

        // No press, no escape -> stay open
        assert!(!should_close_context_menu(menu_rect, false, Some(pos2(10.0, 10.0)), false));
        // Press inside menu -> stay open so item click can register
        assert!(!should_close_context_menu(menu_rect, true, Some(pos2(150.0, 200.0)), false));
        // Press outside menu -> close immediately
        assert!(should_close_context_menu(menu_rect, true, Some(pos2(50.0, 200.0)), false));
        assert!(should_close_context_menu(menu_rect, true, Some(pos2(400.0, 500.0)), false));
        assert!(should_close_context_menu(menu_rect, true, None, false));
        // Escape key -> close
        assert!(should_close_context_menu(menu_rect, false, Some(pos2(150.0, 200.0)), true));
    }

    #[test]
    fn test_cross_platform_path_and_uri_helpers() {
        use std::path::Path;
        use crate::fs::platform::{
            is_hidden_entry, is_root_path, normalize_decoded_uri_path_for_os,
            normalize_path_str_for_file_uri, path_display_name,
        };

        assert_eq!(path_display_name(Path::new("/home/gustavo/Descargas")), "Descargas");
        assert_eq!(path_display_name(Path::new("/")), "/");
        assert!(is_root_path(Path::new("/")));
        assert!(!is_root_path(Path::new("/tmp")));

        // Windows drive paths normalized for RFC 8089 file:// URIs
        assert_eq!(
            normalize_path_str_for_file_uri(r"C:\Users\Gustavo\mi foto.png"),
            "/C:/Users/Gustavo/mi foto.png"
        );
        assert_eq!(
            normalize_path_str_for_file_uri("/home/gustavo/doc.txt"),
            "/home/gustavo/doc.txt"
        );

        // Decoded file:// URI path normalization on Windows vs Unix
        assert_eq!(
            normalize_decoded_uri_path_for_os("/C:/Users/Gustavo/doc.txt".to_string(), true),
            r"C:\Users\Gustavo\doc.txt"
        );
        assert_eq!(
            normalize_decoded_uri_path_for_os("/home/gustavo/doc.txt".to_string(), false),
            "/home/gustavo/doc.txt"
        );

        assert!(is_hidden_entry(".gitignore", None));
        assert!(!is_hidden_entry("README.md", None));
    }

    #[test]
    fn test_grid_2d_arrow_navigation_ungrouped_and_date_grouped() {
        use crate::ui::views::{compute_grid_arrow_target, GridNavDirection};

        // Ungrouped 4-column grid with 10 items:
        // Row 0: 0 1 2 3
        // Row 1: 4 5 6 7
        // Row 2: 8 9
        let sec = [10usize];
        assert_eq!(compute_grid_arrow_target(None, &sec, 4, GridNavDirection::Right), Some(0));
        assert_eq!(compute_grid_arrow_target(None, &sec, 4, GridNavDirection::Down), Some(0));
        assert_eq!(compute_grid_arrow_target(None, &sec, 4, GridNavDirection::Left), Some(9));

        assert_eq!(compute_grid_arrow_target(Some(1), &sec, 4, GridNavDirection::Right), Some(2));
        assert_eq!(compute_grid_arrow_target(Some(1), &sec, 4, GridNavDirection::Left), Some(0));
        assert_eq!(compute_grid_arrow_target(Some(1), &sec, 4, GridNavDirection::Down), Some(5));
        assert_eq!(compute_grid_arrow_target(Some(1), &sec, 4, GridNavDirection::Up), Some(1));

        // Moving down into a shorter last row clamps to last column in that row
        assert_eq!(compute_grid_arrow_target(Some(6), &sec, 4, GridNavDirection::Down), Some(9));
        assert_eq!(compute_grid_arrow_target(Some(7), &sec, 4, GridNavDirection::Down), Some(9));
        assert_eq!(compute_grid_arrow_target(Some(9), &sec, 4, GridNavDirection::Up), Some(5));

        // Date-grouped 4-column grid: Group 0 (3 items: 0,1,2), Group 1 (5 items: 3,4,5,6 / 7)
        let grouped = [3usize, 5usize];
        assert_eq!(compute_grid_arrow_target(Some(2), &grouped, 4, GridNavDirection::Down), Some(5));
        assert_eq!(compute_grid_arrow_target(Some(6), &grouped, 4, GridNavDirection::Up), Some(2));
        assert_eq!(compute_grid_arrow_target(Some(6), &grouped, 4, GridNavDirection::Down), Some(7));
        assert_eq!(compute_grid_arrow_target(Some(2), &grouped, 4, GridNavDirection::Right), Some(3));
        assert_eq!(compute_grid_arrow_target(Some(3), &grouped, 4, GridNavDirection::Left), Some(2));
    }

    #[test]
    fn test_open_with_desktop_parsing_scoring_and_exec_expansion() {
        use std::path::Path;
        use crate::fs::open_with::{
            build_exec_args, parse_desktop_entry, score_mime_match, split_exec_tokens,
        };

        let sample_desktop = r#"
[Desktop Entry]
Type=Application
Name=Image Viewer
Name[es]=Visor de imágenes
GenericName=Image Viewer
GenericName[es]=Visor de imágenes
Exec="/usr/bin/loupe" --new-window %U
Icon=org.gnome.Loupe
MimeType=image/png;image/jpeg;image/webp;
Terminal=false

[Desktop Action NewWindow]
Name=New Window
Exec=loupe --new-window
"#;

        let parsed = parse_desktop_entry("org.gnome.Loupe.desktop", sample_desktop, Some("es"))
            .expect("Should parse valid desktop entry");
        assert_eq!(parsed.name, "Visor de imágenes");
        assert_eq!(parsed.icon.as_deref(), Some("org.gnome.Loupe"));
        assert_eq!(parsed.mime_types, vec!["image/png", "image/jpeg", "image/webp"]);
        assert!(!parsed.terminal);

        // NoDisplay / Hidden should be skipped
        let hidden_desktop = "[Desktop Entry]\nType=Application\nName=Hidden\nExec=foo\nNoDisplay=true\n";
        assert!(parse_desktop_entry("hidden.desktop", hidden_desktop, None).is_none());

        // Exec token splitting & %f/%u expansion
        assert_eq!(
            split_exec_tokens(r#""/usr/bin/my app" --flag='a b' %f"#),
            vec!["/usr/bin/my app", "--flag=a b", "%f"]
        );
        let args = build_exec_args("gimp %f %i", Path::new("/tmp/mi foto.png"));
        assert_eq!(args, vec!["gimp", "/tmp/mi foto.png"]);

        let args_no_placeholder = build_exec_args("code --wait", Path::new("/tmp/test.rs"));
        assert_eq!(args_no_placeholder, vec!["code", "--wait", "/tmp/test.rs"]);

        // MIME scoring: exact > wildcard > text/plain for code > same media family > unrelated
        assert_eq!(
            score_mime_match(&parsed.mime_types, Some("image/png"), true),
            (150, true)
        );
        assert_eq!(
            score_mime_match(&parsed.mime_types, Some("image/png"), false),
            (100, true)
        );
        assert_eq!(
            score_mime_match(&parsed.mime_types, Some("image/gif"), false),
            (30, false)
        );
        assert_eq!(
            score_mime_match(&["text/plain".to_string()], Some("application/json"), false),
            (60, false)
        );
        assert_eq!(
            score_mime_match(&["application/pdf".to_string()], Some("image/png"), false),
            (0, false)
        );
    }

    #[test]
    fn test_context_menu_submenu_keeps_menu_open_when_clicking_inside_submenu() {
        use crate::ui::context_menu::should_close_context_menu_with_submenu;
        use egui::{pos2, Rect};

        let menu_rect = Rect::from_min_max(pos2(100.0, 100.0), pos2(335.0, 420.0));
        let submenu_rect = Some(Rect::from_min_max(pos2(337.0, 150.0), pos2(582.0, 350.0)));

        // Clicking inside submenu should NOT close the menu
        assert!(!should_close_context_menu_with_submenu(
            menu_rect,
            submenu_rect,
            true,
            Some(pos2(400.0, 200.0)),
            false,
        ));
        // Clicking outside both should close
        assert!(should_close_context_menu_with_submenu(
            menu_rect,
            submenu_rect,
            true,
            Some(pos2(600.0, 200.0)),
            false,
        ));
    }

    #[test]
    fn test_properties_folder_stats_and_custom_folder_icon_config() {
        use crate::config::AppConfig;
        use crate::ui::dialogs::compute_folder_stats;

        let dir = std::env::temp_dir().join("rocofile_test_props_stats");
        let _ = std::fs::remove_dir_all(&dir);
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(dir.join("a.txt"), b"hello").unwrap();
        std::fs::write(sub.join("b.bin"), b"12345678").unwrap();

        let stats = compute_folder_stats(&dir);
        assert_eq!(stats.file_count, 2);
        assert_eq!(stats.dir_count, 1);
        assert_eq!(stats.total_bytes, 13);

        let mut cfg = AppConfig::default();
        cfg.custom_folder_icons.insert(dir.clone(), "folder-music".to_string());
        let new_dir = dir.with_file_name("props_stats_renamed");
        cfg.rename_custom_folder_icon(&dir, new_dir.clone());
        assert!(!cfg.custom_folder_icons.contains_key(&dir));
        assert_eq!(
            cfg.custom_folder_icons.get(&new_dir).map(|s| s.as_str()),
            Some("folder-music")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_cloud_status_from_windows_attributes_and_effective_status() {
        use std::path::PathBuf;
        use crate::fs::cloud::{
            cloud_provider_label, cloud_status_from_windows_attributes, effective_cloud_status,
            is_path_in_cloud_drive, CloudStatus, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_PINNED,
            FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
            FILE_ATTRIBUTE_UNPINNED,
        };
        use crate::fs::drives::{DriveItem, DriveKind};

        assert_eq!(cloud_status_from_windows_attributes(0x20), CloudStatus::None);
        assert_eq!(
            cloud_status_from_windows_attributes(FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS),
            CloudStatus::CloudOnly
        );
        assert_eq!(
            cloud_status_from_windows_attributes(FILE_ATTRIBUTE_RECALL_ON_OPEN),
            CloudStatus::CloudOnly
        );
        assert_eq!(
            cloud_status_from_windows_attributes(FILE_ATTRIBUTE_OFFLINE),
            CloudStatus::CloudOnly
        );
        assert_eq!(
            cloud_status_from_windows_attributes(FILE_ATTRIBUTE_PINNED),
            CloudStatus::AlwaysLocal
        );
        assert_eq!(
            cloud_status_from_windows_attributes(FILE_ATTRIBUTE_UNPINNED),
            CloudStatus::LocalCached
        );

        let cloud_drives = vec![
            DriveItem {
                id: "onedrive_1".to_string(),
                name: "OneDrive".to_string(),
                kind: DriveKind::OneDrive,
                path: Some(PathBuf::from("/tmp/OneDrive")),
                device_path: None,
                activation_uri: None,
                size_desc: "Sincronizado".to_string(),
                fs_type: "onedrive".to_string(),
                is_mounted: true,
                can_mount: false,
                can_unmount: false,
            },
            DriveItem {
                id: "gdrive_1".to_string(),
                name: "Google Drive".to_string(),
                kind: DriveKind::GoogleDrive,
                path: Some(PathBuf::from("/tmp/Google Drive")),
                device_path: None,
                activation_uri: None,
                size_desc: "Sincronizado".to_string(),
                fs_type: "cloud".to_string(),
                is_mounted: true,
                can_mount: false,
                can_unmount: false,
            },
        ];

        let od_file = PathBuf::from("/tmp/OneDrive/Docs/report.pdf");
        let gd_file = PathBuf::from("/tmp/Google Drive/Photos/img.png");
        let local_file = PathBuf::from("/tmp/Downloads/file.txt");

        assert!(is_path_in_cloud_drive(&od_file, &cloud_drives));
        assert!(is_path_in_cloud_drive(&gd_file, &cloud_drives));
        assert!(!is_path_in_cloud_drive(&local_file, &cloud_drives));

        assert_eq!(cloud_provider_label(&od_file, &cloud_drives), Some("OneDrive"));
        assert_eq!(cloud_provider_label(&gd_file, &cloud_drives), Some("Google Drive"));
        assert_eq!(cloud_provider_label(&local_file, &cloud_drives), None);

        assert_eq!(
            effective_cloud_status(CloudStatus::None, &od_file, &cloud_drives),
            CloudStatus::LocalCached
        );
        assert_eq!(
            effective_cloud_status(CloudStatus::CloudOnly, &od_file, &cloud_drives),
            CloudStatus::CloudOnly
        );
        assert_eq!(
            effective_cloud_status(CloudStatus::None, &local_file, &cloud_drives),
            CloudStatus::None
        );
    }
}
