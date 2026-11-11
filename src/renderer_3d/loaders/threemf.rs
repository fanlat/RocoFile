use std::fs::File;
use std::io::Read;
use std::path::Path;
use super::super::mesh::{Mesh3D, Vec3};
use quick_xml::events::Event;
use quick_xml::Reader;

pub fn load_3mf(path: &Path) -> Result<Mesh3D, String> {
    let file = File::open(path).map_err(|e| format!("Error abriendo archivo 3MF: {}", e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Error leyendo ZIP 3MF: {}", e))?;

    // Find the 3dmodel.model file (typically "3D/3dmodel.model")
    let mut model_content = String::new();
    let mut found = false;

    for i in 0..archive.len() {
        let mut zip_file = archive.by_index(i).map_err(|e| e.to_string())?;
        let name_cow = zip_file.name().map_err(|e| e.to_string())?;
        if name_cow.ends_with(".model") {
            zip_file.read_to_string(&mut model_content).map_err(|e| e.to_string())?;
            found = true;
            break;
        }
    }

    if !found {
        return Err("No se encontró estructura de modelo 3D válida en el archivo 3MF".to_string());
    }

    // Parse XML
    let mut reader = Reader::from_str(&model_content);
    reader.config_mut().trim_text(true);

    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Empty(ref e)) | Ok(Event::Start(ref e)) => {
                let name = e.name();
                let local_name = name.into_inner();

                if local_name.ends_with("vertex") {
                    let mut x = 0.0f32;
                    let mut y = 0.0f32;
                    let mut z = 0.0f32;

                    for attr in e.attributes().flatten() {
                        let key = attr.key.into_inner();
                        let val_str = attr.value.as_ref();
                        if key.ends_with("x") {
                            x = val_str.parse().unwrap_or(0.0);
                        } else if key.ends_with("y") {
                            y = val_str.parse().unwrap_or(0.0);
                        } else if key.ends_with("z") {
                            z = val_str.parse().unwrap_or(0.0);
                        }
                    }
                    vertices.push(Vec3::new(x, y, z));
                } else if local_name.ends_with("triangle") {
                    let mut v1 = 0u32;
                    let mut v2 = 0u32;
                    let mut v3 = 0u32;

                    for attr in e.attributes().flatten() {
                        let key = attr.key.into_inner();
                        let val_str = attr.value.as_ref();
                        if key.ends_with("v1") {
                            v1 = val_str.parse().unwrap_or(0);
                        } else if key.ends_with("v2") {
                            v2 = val_str.parse().unwrap_or(0);
                        } else if key.ends_with("v3") {
                            v3 = val_str.parse().unwrap_or(0);
                        }
                    }
                    triangles.push([v1, v2, v3]);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("Error analizando XML 3MF: {}", e)),
            _ => {}
        }
        buf.clear();
    }

    if vertices.is_empty() || triangles.is_empty() {
        return Err("No se encontraron geometrías utilizables en el archivo 3MF".to_string());
    }

    let mut mesh = Mesh3D {
        vertices,
        triangles,
        face_normals: Vec::new(),
        min_bounds: Vec3::ZERO,
        max_bounds: Vec3::ZERO,
        center: Vec3::ZERO,
        radius: 1.0,
    };
    mesh.compute_bounds_and_normals();
    Ok(mesh)
}
