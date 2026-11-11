use std::path::Path;
use super::super::mesh::{Mesh3D, Vec3};

pub fn load_obj(path: &Path) -> Result<Mesh3D, String> {
    let load_options = tobj::LoadOptions {
        single_index: true,
        triangulate: true,
        ignore_points: true,
        ignore_lines: true,
    };

    let (models, _) = tobj::load_obj(path, &load_options)
        .map_err(|e| format!("Error cargando modelo OBJ: {}", e))?;

    if models.is_empty() {
        return Err("El archivo OBJ no contiene modelos".to_string());
    }

    let mut all_vertices = Vec::new();
    let mut all_triangles = Vec::new();

    for model in models {
        let mesh = model.mesh;
        let base_idx = all_vertices.len() as u32;

        for chunk in mesh.positions.chunks_exact(3) {
            all_vertices.push(Vec3::new(chunk[0], chunk[1], chunk[2]));
        }

        for chunk in mesh.indices.chunks_exact(3) {
            all_triangles.push([
                base_idx + chunk[0],
                base_idx + chunk[1],
                base_idx + chunk[2],
            ]);
        }
    }

    if all_vertices.is_empty() {
        return Err("No se encontraron vértices en el archivo OBJ".to_string());
    }

    let mut mesh = Mesh3D {
        vertices: all_vertices,
        triangles: all_triangles,
        face_normals: Vec::new(),
        min_bounds: Vec3::ZERO,
        max_bounds: Vec3::ZERO,
        center: Vec3::ZERO,
        radius: 1.0,
    };
    mesh.compute_bounds_and_normals();
    Ok(mesh)
}
