

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };

    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn add(&self, o: &Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }

    pub fn sub(&self, o: &Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }

    pub fn scale(&self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }

    pub fn dot(&self, o: &Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(&self, o: &Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    pub fn length(&self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn normalize(&self) -> Self {
        let len = self.length();
        if len > 1e-6 {
            self.scale(1.0 / len)
        } else {
            Self::ZERO
        }
    }
}

#[derive(Debug, Clone)]
pub struct Mesh3D {
    pub vertices: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    pub face_normals: Vec<Vec3>,
    pub min_bounds: Vec3,
    pub max_bounds: Vec3,
    pub center: Vec3,
    pub radius: f32,
}

impl Mesh3D {
    #[allow(dead_code)]
    pub fn empty() -> Self {
        Self {
            vertices: Vec::new(),
            triangles: Vec::new(),
            face_normals: Vec::new(),
            min_bounds: Vec3::ZERO,
            max_bounds: Vec3::ZERO,
            center: Vec3::ZERO,
            radius: 1.0,
        }
    }

    pub fn compute_bounds_and_normals(&mut self) {
        if self.vertices.is_empty() {
            return;
        }

        let mut min = self.vertices[0];
        let mut max = self.vertices[0];

        for v in &self.vertices {
            min.x = min.x.min(v.x);
            min.y = min.y.min(v.y);
            min.z = min.z.min(v.z);
            max.x = max.x.max(v.x);
            max.y = max.y.max(v.y);
            max.z = max.z.max(v.z);
        }

        self.min_bounds = min;
        self.max_bounds = max;
        self.center = min.add(&max).scale(0.5);

        let mut max_dist_sq: f32 = 0.0;
        for v in &self.vertices {
            let offset = v.sub(&self.center);
            let dist_sq = offset.x * offset.x + offset.y * offset.y + offset.z * offset.z;
            if dist_sq > max_dist_sq {
                max_dist_sq = dist_sq;
            }
        }
        self.radius = max_dist_sq.sqrt().max(0.001);

        // Compute face normals
        self.face_normals.clear();
        self.face_normals.reserve(self.triangles.len());
        for tri in &self.triangles {
            let v0 = self.vertices.get(tri[0] as usize);
            let v1 = self.vertices.get(tri[1] as usize);
            let v2 = self.vertices.get(tri[2] as usize);

            if let (Some(v0), Some(v1), Some(v2)) = (v0, v1, v2) {
                let edge1 = v1.sub(v0);
                let edge2 = v2.sub(v0);
                let norm = edge1.cross(&edge2).normalize();
                self.face_normals.push(norm);
            } else {
                self.face_normals.push(Vec3::new(0.0, 1.0, 0.0));
            }
        }
    }

    pub fn dimensions(&self) -> Vec3 {
        self.max_bounds.sub(&self.min_bounds)
    }
}
