use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use super::super::mesh::{Mesh3D, Vec3};

pub fn load_stl(path: &Path) -> Result<Mesh3D, String> {
    let file = File::open(path).map_err(|e| format!("Error abriendo archivo STL: {}", e))?;
    let mut reader = BufReader::new(file);

    // Read first 80 bytes
    let mut header = [0u8; 80];
    let bytes_read = reader.read(&mut header).map_err(|e| e.to_string())?;
    if bytes_read < 80 {
        return Err("Archivo STL truncado".to_string());
    }

    // Try reading as binary first
    let mut count_bytes = [0u8; 4];
    if reader.read_exact(&mut count_bytes).is_ok() {
        let num_triangles = u32::from_le_bytes(count_bytes) as usize;
        let file_len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        let expected_len = 84 + (num_triangles as u64) * 50;

        // Verify if file size matches binary STL specification
        if file_len == expected_len && num_triangles > 0 && num_triangles < 5_000_000 {
            return load_binary_stl(&mut reader, num_triangles);
        }
    }

    // Fallback: Try ASCII STL
    load_ascii_stl(path)
}

fn load_binary_stl(reader: &mut impl Read, num_triangles: usize) -> Result<Mesh3D, String> {
    let mut vertices = Vec::with_capacity(num_triangles * 3);
    let mut triangles = Vec::with_capacity(num_triangles);

    let mut buf = vec![0u8; num_triangles * 50];
    reader.read_exact(&mut buf).map_err(|e| format!("Error leyendo triángulos STL binario: {}", e))?;

    let mut vert_idx = 0u32;
    for chunk in buf.chunks_exact(50) {
        // chunk[0..12]: normal
        // chunk[12..24]: v1
        let v1_x = f32::from_le_bytes([chunk[12], chunk[13], chunk[14], chunk[15]]);
        let v1_y = f32::from_le_bytes([chunk[16], chunk[17], chunk[18], chunk[19]]);
        let v1_z = f32::from_le_bytes([chunk[20], chunk[21], chunk[22], chunk[23]]);

        // chunk[24..36]: v2
        let v2_x = f32::from_le_bytes([chunk[24], chunk[25], chunk[26], chunk[27]]);
        let v2_y = f32::from_le_bytes([chunk[28], chunk[29], chunk[30], chunk[31]]);
        let v2_z = f32::from_le_bytes([chunk[32], chunk[33], chunk[34], chunk[35]]);

        // chunk[36..48]: v3
        let v3_x = f32::from_le_bytes([chunk[36], chunk[37], chunk[38], chunk[39]]);
        let v3_y = f32::from_le_bytes([chunk[40], chunk[41], chunk[42], chunk[43]]);
        let v3_z = f32::from_le_bytes([chunk[44], chunk[45], chunk[46], chunk[47]]);

        vertices.push(Vec3::new(v1_x, v1_y, v1_z));
        vertices.push(Vec3::new(v2_x, v2_y, v2_z));
        vertices.push(Vec3::new(v3_x, v3_y, v3_z));

        triangles.push([vert_idx, vert_idx + 1, vert_idx + 2]);
        vert_idx += 3;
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

fn load_ascii_stl(path: &Path) -> Result<Mesh3D, String> {
    let content = std::fs::read_to_string(path).map_err(|e| format!("Error leyendo STL ASCII: {}", e))?;
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let mut current_facet_verts = Vec::with_capacity(3);

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("vertex") {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() >= 4 {
                if let (Ok(x), Ok(y), Ok(z)) = (parts[1].parse::<f32>(), parts[2].parse::<f32>(), parts[3].parse::<f32>()) {
                    current_facet_verts.push(Vec3::new(x, y, z));
                }
            }
        } else if trimmed.starts_with("endfacet") {
            if current_facet_verts.len() == 3 {
                let base_idx = vertices.len() as u32;
                vertices.extend_from_slice(&current_facet_verts);
                triangles.push([base_idx, base_idx + 1, base_idx + 2]);
            }
            current_facet_verts.clear();
        }
    }

    if vertices.is_empty() {
        return Err("No se encontraron caras válidas en el archivo STL".to_string());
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
