use egui::{Color32, Mesh, Painter, Pos2, Rect, Stroke};
use super::mesh::{Mesh3D, Vec3};

#[derive(Debug, Clone)]
pub struct OrbitCamera {
    pub yaw: f32,       // horizontal angle in radians
    pub pitch: f32,     // vertical angle in radians
    pub distance: f32,  // zoom distance factor (1.0 = fit)
    pub pan_x: f32,
    pub pan_y: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            yaw: 0.8,
            pitch: 0.5,
            distance: 2.2,
            pan_x: 0.0,
            pan_y: 0.0,
        }
    }
}

impl OrbitCamera {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn handle_input(&mut self, response: &egui::Response, ui: &egui::Ui) {
        if response.dragged_by(egui::PointerButton::Primary) {
            let delta = response.drag_delta();
            self.yaw += delta.x * 0.01;
            self.pitch = (self.pitch + delta.y * 0.01).clamp(-1.5, 1.5);
        }

        if response.dragged_by(egui::PointerButton::Secondary) || response.dragged_by(egui::PointerButton::Middle) {
            let delta = response.drag_delta();
            self.pan_x += delta.x * 0.005 * self.distance;
            self.pan_y += delta.y * 0.005 * self.distance;
        }

        let scroll_delta = ui.input(|i| i.smooth_scroll_delta.y);
        if response.hovered() && scroll_delta.abs() > 0.1 {
            let zoom_factor = if scroll_delta > 0.0 { 0.9 } else { 1.1 };
            self.distance = (self.distance * zoom_factor).clamp(0.2, 20.0);
        }
    }

    /// Renders the 3D mesh into the egui Painter inside the given viewport Rect
    pub fn render(
        &self,
        painter: &Painter,
        rect: Rect,
        mesh: &Mesh3D,
        base_color: Color32,
        wireframe: bool,
    ) {
        if mesh.vertices.is_empty() || mesh.triangles.is_empty() {
            return;
        }

        let center_x = rect.center().x + self.pan_x * rect.width();
        let center_y = rect.center().y + self.pan_y * rect.height();
        let scale = (rect.width().min(rect.height()) * 0.5) / (mesh.radius * self.distance);

        // Rotation angles
        let cos_y = self.yaw.cos();
        let sin_y = self.yaw.sin();
        let cos_p = self.pitch.cos();
        let sin_p = self.pitch.sin();

        // Directional light in world space
        let light_dir = Vec3::new(0.5, 0.8, 0.6).normalize();

        // Rotate vertices to camera space
        let mut transformed_verts: Vec<(Pos2, f32)> = Vec::with_capacity(mesh.vertices.len());
        for v in &mesh.vertices {
            // Center model at origin
            let cx = v.x - mesh.center.x;
            let cy = v.y - mesh.center.y;
            let cz = v.z - mesh.center.z;

            // Rotate around Y axis (yaw)
            let x1 = cx * cos_y + cz * sin_y;
            let y1 = cy;
            let z1 = -cx * sin_y + cz * cos_y;

            // Rotate around X axis (pitch)
            let x2 = x1;
            let y2 = y1 * cos_p - z1 * sin_p;
            let z2 = y1 * sin_p + z1 * cos_p;

            // Simple perspective factor (slight depth)
            let perspective = 1.0 / (1.0 + z2 / (mesh.radius * 3.0 * self.distance)).max(0.2);

            let screen_x = center_x + x2 * scale * perspective;
            let screen_y = center_y - y2 * scale * perspective; // Flip Y for screen space

            transformed_verts.push((Pos2::new(screen_x, screen_y), z2));
        }

        // Project and cull triangles
        // Depth-sorted triangles for correct rendering order
        let mut visible_triangles: Vec<(usize, f32)> = Vec::with_capacity(mesh.triangles.len());

        for (idx, tri) in mesh.triangles.iter().enumerate() {
            let (p0, z0) = transformed_verts[tri[0] as usize];
            let (p1, z1) = transformed_verts[tri[1] as usize];
            let (p2, z2) = transformed_verts[tri[2] as usize];

            // 2D cross product for back-face culling
            let cross2d = (p1.x - p0.x) * (p2.y - p0.y) - (p1.y - p0.y) * (p2.x - p0.x);
            if cross2d <= 0.0 {
                continue; // Back-facing triangle
            }

            let avg_z = (z0 + z1 + z2) / 3.0;
            visible_triangles.push((idx, avg_z));
        }

        // Sort triangles back-to-front (Painter's algorithm)
        visible_triangles.sort_unstable_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));

        // Subdivide into batches if needed (egui Mesh allows up to 65k vertices per batch)
        let mut egui_mesh = Mesh::default();

        let base_r = base_color.r() as f32;
        let base_g = base_color.g() as f32;
        let base_b = base_color.b() as f32;

        let ambient = 0.25;

        for (idx, _) in visible_triangles {
            let tri = mesh.triangles[idx];
            let normal = mesh.face_normals.get(idx).copied().unwrap_or(Vec3::new(0.0, 1.0, 0.0));

            // Rotate normal
            let nx1 = normal.x * cos_y + normal.z * sin_y;
            let ny1 = normal.y;
            let nz1 = -normal.x * sin_y + normal.z * cos_y;

            let nx2 = nx1;
            let ny2 = ny1 * cos_p - nz1 * sin_p;
            let nz2 = ny1 * sin_p + nz1 * cos_p;
            let rot_norm = Vec3::new(nx2, ny2, nz2);

            // Shading: ambient + diffuse
            let diff = rot_norm.dot(&light_dir).max(0.0);
            let shade = (ambient + (1.0 - ambient) * diff).clamp(0.1, 1.0);

            let shaded_color = Color32::from_rgb(
                (base_r * shade) as u8,
                (base_g * shade) as u8,
                (base_b * shade) as u8,
            );

            let (p0, _) = transformed_verts[tri[0] as usize];
            let (p1, _) = transformed_verts[tri[1] as usize];
            let (p2, _) = transformed_verts[tri[2] as usize];

            if egui_mesh.vertices.len() + 3 > 65000 {
                painter.add(egui::Shape::mesh(egui_mesh));
                egui_mesh = Mesh::default();
            }

            let start_v = egui_mesh.vertices.len() as u32;
            egui_mesh.colored_vertex(p0, shaded_color);
            egui_mesh.colored_vertex(p1, shaded_color);
            egui_mesh.colored_vertex(p2, shaded_color);

            egui_mesh.add_triangle(start_v, start_v + 1, start_v + 2);

            if wireframe {
                let wire_color = Color32::from_black_alpha(40);
                painter.line_segment([p0, p1], Stroke::new(1.0, wire_color));
                painter.line_segment([p1, p2], Stroke::new(1.0, wire_color));
                painter.line_segment([p2, p0], Stroke::new(1.0, wire_color));
            }
        }

        if !egui_mesh.vertices.is_empty() {
            painter.add(egui::Shape::mesh(egui_mesh));
        }
    }
}
