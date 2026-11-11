#[cfg(test)]
mod tests {
    use std::io::Write;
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
}
