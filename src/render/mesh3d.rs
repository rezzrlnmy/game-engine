use super::Color;
use crate::math::{Vec2, Vec3};
use std::f32::consts::TAU;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex3D {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    pub color: Color,
}

impl Vertex3D {
    #[inline]
    pub const fn new(position: Vec3, normal: Vec3, uv: Vec2, color: Color) -> Self {
        Self {
            position,
            normal,
            uv,
            color,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Mesh3D {
    pub vertices: Vec<Vertex3D>,
    pub indices: Vec<[usize; 3]>,
}

impl Mesh3D {
    pub fn new(vertices: Vec<Vertex3D>, indices: Vec<[usize; 3]>) -> Self {
        Self { vertices, indices }
    }

    pub fn from_preset(preset: &str) -> Self {
        let trimmed = preset.trim();
        if let Some(path) = trimmed.strip_prefix("obj:") {
            if let Ok(mesh) = Self::load_obj(path.trim()) {
                return mesh;
            }
            return Self::cube(Vec3::ONE);
        }
        match trimmed.to_lowercase().as_str() {
            "cube" | "box" => Self::cube(Vec3::ONE),
            "sphere" => Self::sphere(0.5, 12, 18),
            "plane" => Self::plane(4.0, 4.0, 4, 4, 2.0),
            "cylinder" => Self::cylinder(0.5, 0.5, 1.0, 16),
            "cone" => Self::cylinder(0.0, 0.5, 1.0, 16),
            "pyramid" => Self::pyramid(1.0, 1.0),
            "torus" => Self::torus(0.5, 0.18, 18, 10),
            "capsule" => Self::capsule(0.35, 0.8, 6, 14),
            _ => Self::cube(Vec3::ONE),
        }
    }

    /// Axis-aligned box centered at origin with outward CCW faces.
    pub fn cube(size: Vec3) -> Self {
        let hx = size.x * 0.5;
        let hy = size.y * 0.5;
        let hz = size.z * 0.5;

        let faces: [([Vec3; 4], Vec3); 6] = [
            // +Z (front)
            (
                [
                    Vec3::new(-hx, -hy, hz),
                    Vec3::new(hx, -hy, hz),
                    Vec3::new(hx, hy, hz),
                    Vec3::new(-hx, hy, hz),
                ],
                Vec3::BACK,
            ),
            // -Z (back)
            (
                [
                    Vec3::new(hx, -hy, -hz),
                    Vec3::new(-hx, -hy, -hz),
                    Vec3::new(-hx, hy, -hz),
                    Vec3::new(hx, hy, -hz),
                ],
                Vec3::FORWARD,
            ),
            // +X (right)
            (
                [
                    Vec3::new(hx, -hy, hz),
                    Vec3::new(hx, -hy, -hz),
                    Vec3::new(hx, hy, -hz),
                    Vec3::new(hx, hy, hz),
                ],
                Vec3::RIGHT,
            ),
            // -X (left)
            (
                [
                    Vec3::new(-hx, -hy, -hz),
                    Vec3::new(-hx, -hy, hz),
                    Vec3::new(-hx, hy, hz),
                    Vec3::new(-hx, hy, -hz),
                ],
                Vec3::LEFT,
            ),
            // +Y (top)
            (
                [
                    Vec3::new(-hx, hy, hz),
                    Vec3::new(hx, hy, hz),
                    Vec3::new(hx, hy, -hz),
                    Vec3::new(-hx, hy, -hz),
                ],
                Vec3::UP,
            ),
            // -Y (bottom)
            (
                [
                    Vec3::new(-hx, -hy, -hz),
                    Vec3::new(hx, -hy, -hz),
                    Vec3::new(hx, -hy, hz),
                    Vec3::new(-hx, -hy, hz),
                ],
                Vec3::DOWN,
            ),
        ];

        let uvs = [
            Vec2::new(0.0, 1.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(0.0, 0.0),
        ];

        let mut vertices = Vec::with_capacity(24);
        let mut indices = Vec::with_capacity(12);

        for (corners, normal) in faces {
            let base = vertices.len();
            for i in 0..4 {
                vertices.push(Vertex3D::new(corners[i], normal, uvs[i], Color::WHITE));
            }
            indices.push([base, base + 1, base + 2]);
            indices.push([base, base + 2, base + 3]);
        }

        Self { vertices, indices }
    }

    /// Subdivided horizontal plane at `y = 0` facing `+Y`.
    pub fn plane(width: f32, depth: f32, sub_x: usize, sub_z: usize, uv_tile: f32) -> Self {
        Self::terrain(width, depth, sub_x, sub_z, uv_tile, |_, _| 0.0)
    }

    /// Subdivided heightfield terrain with finite-difference vertex normals.
    pub fn terrain<F: Fn(f32, f32) -> f32>(
        width: f32,
        depth: f32,
        sub_x: usize,
        sub_z: usize,
        uv_tile: f32,
        height_fn: F,
    ) -> Self {
        let sx = sub_x.max(1);
        let sz = sub_z.max(1);
        let cols = sx + 1;
        let rows = sz + 1;

        let mut vertices = Vec::with_capacity(cols * rows);
        let eps = 0.05f32;

        for iz in 0..rows {
            let tz = iz as f32 / sz as f32;
            let z = (tz - 0.5) * depth;
            for ix in 0..cols {
                let tx = ix as f32 / sx as f32;
                let x = (tx - 0.5) * width;
                let y = height_fn(x, z);

                let hx1 = height_fn(x + eps, z);
                let hx0 = height_fn(x - eps, z);
                let hz1 = height_fn(x, z + eps);
                let hz0 = height_fn(x, z - eps);
                let normal = Vec3::new(hx0 - hx1, 2.0 * eps, hz0 - hz1).normalized();

                vertices.push(Vertex3D::new(
                    Vec3::new(x, y, z),
                    normal,
                    Vec2::new(tx * uv_tile, tz * uv_tile),
                    Color::WHITE,
                ));
            }
        }

        let mut indices = Vec::with_capacity(sx * sz * 2);
        for iz in 0..sz {
            for ix in 0..sx {
                let a = iz * cols + ix;
                let b = a + 1;
                let c = (iz + 1) * cols + ix;
                let d = c + 1;
                // CCW looking from +Y (normal = +Y): (a -> c -> d) and (a -> d -> b)
                indices.push([a, c, d]);
                indices.push([a, d, b]);
            }
        }

        Self { vertices, indices }
    }

    /// UV-sphere centered at origin.
    pub fn sphere(radius: f32, rings: usize, sectors: usize) -> Self {
        let rings = rings.max(4);
        let sectors = sectors.max(6);
        let mut vertices = Vec::with_capacity((rings + 1) * (sectors + 1));

        for r in 0..=rings {
            let v = r as f32 / rings as f32;
            let phi = v * std::f32::consts::PI; // 0 (top) to PI (bottom)
            let sin_phi = phi.sin();
            let cos_phi = phi.cos();

            for s in 0..=sectors {
                let u = s as f32 / sectors as f32;
                let theta = u * TAU;
                let nx = sin_phi * theta.sin();
                let ny = cos_phi;
                let nz = sin_phi * theta.cos();
                let normal = Vec3::new(nx, ny, nz).normalized();
                vertices.push(Vertex3D::new(
                    normal * radius,
                    normal,
                    Vec2::new(u, v),
                    Color::WHITE,
                ));
            }
        }

        let mut indices = Vec::with_capacity(rings * sectors * 2);
        let stride = sectors + 1;
        for r in 0..rings {
            for s in 0..sectors {
                let a = r * stride + s;
                let b = a + 1;
                let c = (r + 1) * stride + s;
                let d = c + 1;
                if r != 0 {
                    indices.push([a, c, b]);
                }
                if r != rings - 1 {
                    indices.push([b, c, d]);
                }
            }
        }

        Self { vertices, indices }
    }

    /// Cylinder or cone (`radius_top = 0.0`) centered at origin along Y axis.
    pub fn cylinder(radius_top: f32, radius_bottom: f32, height: f32, segments: usize) -> Self {
        let segs = segments.max(3);
        let hy = height * 0.5;
        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        let slope_y = radius_bottom - radius_top;
        // Side wall
        let side_base = vertices.len();
        for i in 0..=segs {
            let u = i as f32 / segs as f32;
            let theta = u * TAU;
            let (st, ct) = theta.sin_cos();
            let normal = Vec3::new(st * height, slope_y, ct * height).normalized();

            vertices.push(Vertex3D::new(
                Vec3::new(st * radius_top, hy, ct * radius_top),
                normal,
                Vec2::new(u, 0.0),
                Color::WHITE,
            ));
            vertices.push(Vertex3D::new(
                Vec3::new(st * radius_bottom, -hy, ct * radius_bottom),
                normal,
                Vec2::new(u, 1.0),
                Color::WHITE,
            ));
        }

        for i in 0..segs {
            let top0 = side_base + i * 2;
            let bot0 = top0 + 1;
            let top1 = top0 + 2;
            let bot1 = top0 + 3;
            indices.push([top0, bot0, bot1]);
            indices.push([top0, bot1, top1]);
        }

        // Top cap (+Y)
        if radius_top > 1e-4 {
            let center_idx = vertices.len();
            vertices.push(Vertex3D::new(
                Vec3::new(0.0, hy, 0.0),
                Vec3::UP,
                Vec2::new(0.5, 0.5),
                Color::WHITE,
            ));
            let ring_start = vertices.len();
            for i in 0..=segs {
                let theta = (i as f32 / segs as f32) * TAU;
                let (st, ct) = theta.sin_cos();
                vertices.push(Vertex3D::new(
                    Vec3::new(st * radius_top, hy, ct * radius_top),
                    Vec3::UP,
                    Vec2::new(0.5 + st * 0.5, 0.5 - ct * 0.5),
                    Color::WHITE,
                ));
            }
            for i in 0..segs {
                indices.push([center_idx, ring_start + i, ring_start + i + 1]);
            }
        }

        // Bottom cap (-Y)
        if radius_bottom > 1e-4 {
            let center_idx = vertices.len();
            vertices.push(Vertex3D::new(
                Vec3::new(0.0, -hy, 0.0),
                Vec3::DOWN,
                Vec2::new(0.5, 0.5),
                Color::WHITE,
            ));
            let ring_start = vertices.len();
            for i in 0..=segs {
                let theta = (i as f32 / segs as f32) * TAU;
                let (st, ct) = theta.sin_cos();
                vertices.push(Vertex3D::new(
                    Vec3::new(st * radius_bottom, -hy, ct * radius_bottom),
                    Vec3::DOWN,
                    Vec2::new(0.5 + st * 0.5, 0.5 + ct * 0.5),
                    Color::WHITE,
                ));
            }
            for i in 0..segs {
                indices.push([center_idx, ring_start + i + 1, ring_start + i]);
            }
        }

        Self { vertices, indices }
    }

    /// Square-based pyramid centered vertically at origin.
    pub fn pyramid(base: f32, height: f32) -> Self {
        let h = base * 0.5;
        let hy = height * 0.5;
        let apex = Vec3::new(0.0, hy, 0.0);
        let b0 = Vec3::new(-h, -hy, h);
        let b1 = Vec3::new(h, -hy, h);
        let b2 = Vec3::new(h, -hy, -h);
        let b3 = Vec3::new(-h, -hy, -h);

        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        let side_tris = [(b0, b1, apex), (b1, b2, apex), (b2, b3, apex), (b3, b0, apex)];
        for (p0, p1, p2) in side_tris {
            let normal = (p1 - p0).cross(p2 - p0).normalized();
            let idx = vertices.len();
            vertices.push(Vertex3D::new(p0, normal, Vec2::new(0.0, 1.0), Color::WHITE));
            vertices.push(Vertex3D::new(p1, normal, Vec2::new(1.0, 1.0), Color::WHITE));
            vertices.push(Vertex3D::new(p2, normal, Vec2::new(0.5, 0.0), Color::WHITE));
            indices.push([idx, idx + 1, idx + 2]);
        }

        // Bottom square (-Y)
        let base_idx = vertices.len();
        vertices.push(Vertex3D::new(b0, Vec3::DOWN, Vec2::new(0.0, 0.0), Color::WHITE));
        vertices.push(Vertex3D::new(b3, Vec3::DOWN, Vec2::new(0.0, 1.0), Color::WHITE));
        vertices.push(Vertex3D::new(b2, Vec3::DOWN, Vec2::new(1.0, 1.0), Color::WHITE));
        vertices.push(Vertex3D::new(b1, Vec3::DOWN, Vec2::new(1.0, 0.0), Color::WHITE));
        indices.push([base_idx, base_idx + 1, base_idx + 2]);
        indices.push([base_idx, base_idx + 2, base_idx + 3]);

        Self { vertices, indices }
    }

    /// Torus in XZ plane centered at origin.
    pub fn torus(major_r: f32, minor_r: f32, major_seg: usize, minor_seg: usize) -> Self {
        let maj = major_seg.max(6);
        let min = minor_seg.max(4);
        let mut vertices = Vec::with_capacity((maj + 1) * (min + 1));

        for i in 0..=maj {
            let u = i as f32 / maj as f32;
            let theta = u * TAU;
            let (st, ct) = theta.sin_cos();

            for j in 0..=min {
                let v = j as f32 / min as f32;
                let phi = v * TAU;
                let (sp, cp) = phi.sin_cos();

                let r = major_r + minor_r * cp;
                let pos = Vec3::new(r * ct, minor_r * sp, r * st);
                let center = Vec3::new(major_r * ct, 0.0, major_r * st);
                let normal = (pos - center).normalized();

                vertices.push(Vertex3D::new(pos, normal, Vec2::new(u, v), Color::WHITE));
            }
        }

        let mut indices = Vec::with_capacity(maj * min * 2);
        let stride = min + 1;
        for i in 0..maj {
            for j in 0..min {
                let a = i * stride + j;
                let b = (i + 1) * stride + j;
                let c = i * stride + j + 1;
                let d = (i + 1) * stride + j + 1;
                indices.push([a, c, b]);
                indices.push([b, c, d]);
            }
        }

        Self { vertices, indices }
    }

    /// Vertical capsule centered at origin along Y axis.
    pub fn capsule(radius: f32, cyl_height: f32, rings: usize, segments: usize) -> Self {
        let hemi_rings = rings.max(3);
        let segs = segments.max(6);
        let half_cyl = (cyl_height * 0.5).max(0.0);
        let total_rings = hemi_rings * 2 + 1;

        let mut vertices = Vec::with_capacity((total_rings + 1) * (segs + 1));
        for r in 0..=total_rings {
            let (y_offset, phi) = if r <= hemi_rings {
                let t = r as f32 / hemi_rings as f32;
                (half_cyl, t * std::f32::consts::FRAC_PI_2)
            } else {
                let t = (r - hemi_rings - 1) as f32 / hemi_rings as f32;
                (
                    -half_cyl,
                    std::f32::consts::FRAC_PI_2 + t * std::f32::consts::FRAC_PI_2,
                )
            };
            let sin_phi = phi.sin();
            let cos_phi = phi.cos();
            let v = r as f32 / total_rings as f32;

            for s in 0..=segs {
                let u = s as f32 / segs as f32;
                let theta = u * TAU;
                let nx = sin_phi * theta.sin();
                let ny = cos_phi;
                let nz = sin_phi * theta.cos();
                let normal = Vec3::new(nx, ny, nz).normalized();
                let pos = Vec3::new(normal.x * radius, normal.y * radius + y_offset, normal.z * radius);
                vertices.push(Vertex3D::new(pos, normal, Vec2::new(u, v), Color::WHITE));
            }
        }

        let mut indices = Vec::with_capacity(total_rings * segs * 2);
        let stride = segs + 1;
        for r in 0..total_rings {
            for s in 0..segs {
                let a = r * stride + s;
                let b = a + 1;
                let c = (r + 1) * stride + s;
                let d = c + 1;
                if r != 0 {
                    indices.push([a, c, b]);
                }
                if r != total_rings - 1 {
                    indices.push([b, c, d]);
                }
            }
        }

        Self { vertices, indices }
    }

    /// Parses a Wavefront `.obj` string (supports `v`, `vt`, `vn`, `f` with negative indices & polygons).
    pub fn from_obj_str(src: &str) -> Result<Self, String> {
        let mut positions: Vec<Vec3> = Vec::new();
        let mut uvs: Vec<Vec2> = Vec::new();
        let mut normals: Vec<Vec3> = Vec::new();

        let mut vertices: Vec<Vertex3D> = Vec::new();
        let mut indices: Vec<[usize; 3]> = Vec::new();

        for raw_line in src.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.split_whitespace();
            let Some(cmd) = parts.next() else { continue };

            match cmd {
                "v" => {
                    let vals: Vec<f32> = parts.filter_map(|p| p.parse::<f32>().ok()).collect();
                    if vals.len() >= 3 {
                        positions.push(Vec3::new(vals[0], vals[1], vals[2]));
                    }
                }
                "vt" => {
                    let vals: Vec<f32> = parts.filter_map(|p| p.parse::<f32>().ok()).collect();
                    if vals.len() >= 2 {
                        uvs.push(Vec2::new(vals[0], 1.0 - vals[1]));
                    }
                }
                "vn" => {
                    let vals: Vec<f32> = parts.filter_map(|p| p.parse::<f32>().ok()).collect();
                    if vals.len() >= 3 {
                        normals.push(Vec3::new(vals[0], vals[1], vals[2]).normalized());
                    }
                }
                "f" => {
                    let mut face_verts: Vec<(usize, Option<usize>, Option<usize>)> = Vec::new();
                    for tok in parts {
                        let mut segs = tok.split('/');
                        let v_str = segs.next().unwrap_or("");
                        if v_str.is_empty() {
                            continue;
                        }
                        let v_idx = resolve_obj_index(v_str, positions.len())?;
                        let vt_idx = segs
                            .next()
                            .filter(|s| !s.is_empty())
                            .map(|s| resolve_obj_index(s, uvs.len()))
                            .transpose()?;
                        let vn_idx = segs
                            .next()
                            .filter(|s| !s.is_empty())
                            .map(|s| resolve_obj_index(s, normals.len()))
                            .transpose()?;
                        face_verts.push((v_idx, vt_idx, vn_idx));
                    }

                    if face_verts.len() < 3 {
                        continue;
                    }

                    // Fan triangulation for polygons with >= 3 vertices
                    for i in 1..(face_verts.len() - 1) {
                        let tri_refs = [face_verts[0], face_verts[i], face_verts[i + 1]];
                        let p0 = positions[tri_refs[0].0];
                        let p1 = positions[tri_refs[1].0];
                        let p2 = positions[tri_refs[2].0];
                        let fallback_n = (p1 - p0).cross(p2 - p0).normalized();

                        let base = vertices.len();
                        for (vi, vti, vni) in tri_refs {
                            let pos = positions[vi];
                            let uv = vti.and_then(|idx| uvs.get(idx).copied()).unwrap_or(Vec2::ZERO);
                            let n = vni
                                .and_then(|idx| normals.get(idx).copied())
                                .unwrap_or(fallback_n);
                            vertices.push(Vertex3D::new(pos, n, uv, Color::WHITE));
                        }
                        indices.push([base, base + 1, base + 2]);
                    }
                }
                _ => {}
            }
        }

        if indices.is_empty() {
            return Err("OBJ contains no valid faces".to_string());
        }

        Ok(Self { vertices, indices })
    }

    pub fn load_obj<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let text = std::fs::read_to_string(path.as_ref())
            .map_err(|e| format!("Failed to read OBJ '{}': {}", path.as_ref().display(), e))?;
        Self::from_obj_str(&text)
    }

    pub fn compute_bounds(&self) -> (Vec3, Vec3) {
        if self.vertices.is_empty() {
            return (Vec3::ZERO, Vec3::ZERO);
        }
        let mut min = self.vertices[0].position;
        let mut max = self.vertices[0].position;
        for v in &self.vertices[1..] {
            min = min.min(v.position);
            max = max.max(v.position);
        }
        (min, max)
    }
}

fn resolve_obj_index(token: &str, len: usize) -> Result<usize, String> {
    let raw: isize = token
        .parse()
        .map_err(|_| format!("Invalid OBJ index '{}'", token))?;
    let idx = if raw > 0 {
        (raw - 1) as usize
    } else if raw < 0 {
        let back = (-raw) as usize;
        len.checked_sub(back)
            .ok_or_else(|| format!("Negative OBJ index '{}' out of bounds", token))?
    } else {
        return Err("OBJ indices are 1-based, got 0".to_string());
    };
    if idx >= len {
        return Err(format!("OBJ index {} out of range (len={})", idx, len));
    }
    Ok(idx)
}
