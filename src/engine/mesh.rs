//! Mesh - GPU buffer management for geometry
//!
//! Handles creating and managing vertex/index buffers on the GPU.

use wgpu::Buffer;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::Device;
use wgpu::BufferUsages;

use super::vertex::Vertex;

/// A mesh stored on the GPU
pub struct Mesh {
    /// Vertex buffer
    pub vertex_buffer: Buffer,
    /// Index buffer  
    pub index_buffer: Buffer,
    /// Number of indices
    pub num_indices: u32,
}

impl Mesh {
    /// Create a new mesh from vertices and indices
    pub fn new(device: &Device, vertices: &[Vertex], indices: &[u16]) -> Self {
        let vertex_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("Vertex Buffer"),
            contents: bytemuck::cast_slice(vertices),
            usage: BufferUsages::VERTEX,
        });
        
        let index_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("Index Buffer"),
            contents: bytemuck::cast_slice(indices),
            usage: BufferUsages::INDEX,
        });
        
        Self {
            vertex_buffer,
            index_buffer,
            num_indices: indices.len() as u32,
        }
    }
    
    /// Create a ground plane mesh (deprecated - use Mesh::new with custom vertices)
    #[allow(dead_code)]
    pub fn ground_plane(device: &Device, size: f32, color: [f32; 3]) -> Self {
        let (vertices, indices) = super::vertex::create_ground_plane(size, color);
        Self::new(device, &vertices, &indices)
    }
    
    /// Create a cube mesh (old XY plane style - deprecated)
    #[allow(dead_code)]
    pub fn cube(device: &Device, center: [f32; 3], half_size: f32, color: [f32; 3]) -> Self {
        let (vertices, indices) = super::vertex::create_cube(center, half_size, color);
        let indices_u16: Vec<u16> = indices.into_iter().collect();
        Self::new(device, &vertices, &indices_u16)
    }
    
    /// Create a 3D cube with Y-up coordinate system
    /// Center is [x, y, z] where Y is up
    pub fn cube_3d(device: &Device, center: [f32; 3], half_size: f32, color: [f32; 3]) -> Self {
        let [cx, cy, cz] = center;
        let s = half_size;
        
        // 8 corners of the cube (Y-up, right-handed coordinate system)
        let positions = [
            [cx - s, cy - s, cz - s], // 0: left-bottom-back
            [cx + s, cy - s, cz - s], // 1: right-bottom-back
            [cx + s, cy + s, cz - s], // 2: right-top-back
            [cx - s, cy + s, cz - s], // 3: left-top-back
            [cx - s, cy - s, cz + s], // 4: left-bottom-front
            [cx + s, cy - s, cz + s], // 5: right-bottom-front
            [cx + s, cy + s, cz + s], // 6: right-top-front
            [cx - s, cy + s, cz + s], // 7: left-top-front
        ];
        
        let mut vertices = Vec::with_capacity(24);
        let mut indices = Vec::with_capacity(36);
        
        // Face definitions: (corner indices for CCW winding when viewed from outside, shade)
        let faces = [
            ([0, 3, 2, 1], 0.5),  // Back face (-Z)
            ([4, 5, 6, 7], 0.8),  // Front face (+Z)
            ([0, 4, 7, 3], 0.6),  // Left face (-X)
            ([1, 2, 6, 5], 0.6),  // Right face (+X)
            ([0, 1, 5, 4], 0.4),  // Bottom face (-Y)
            ([3, 7, 6, 2], 1.0),  // Top face (+Y) - brightest
        ];
        
        for (face_corners, shade) in faces {
            let base_idx = vertices.len() as u16;
            let face_color = [color[0] * shade, color[1] * shade, color[2] * shade];
            
            for (i, &corner) in face_corners.iter().enumerate() {
                let tex = match i {
                    0 => [0.0, 1.0],
                    1 => [1.0, 1.0],
                    2 => [1.0, 0.0],
                    3 => [0.0, 0.0],
                    _ => unreachable!(),
                };
                vertices.push(Vertex::new(positions[corner], face_color, tex));
            }
            
            // Two triangles per face (CCW winding)
            indices.extend_from_slice(&[
                base_idx, base_idx + 1, base_idx + 2,
                base_idx, base_idx + 2, base_idx + 3,
            ]);
        }
        
        Self::new(device, &vertices, &indices)
    }

    /// Create a progress bar (two quads: background + fill)
    /// Lies flat on XZ plane, facing up
    pub fn progress_bar(
        device: &Device,
        center: [f32; 3],
        width: f32,
        height: f32,
        progress: f32,
        bg_color: [f32; 3],
        fill_color: [f32; 3],
    ) -> Self {
        let [cx, cy, cz] = center;
        let half_w = width / 2.0;
        let half_h = height / 2.0;
        let progress = progress.clamp(0.0, 1.0);
        
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        
        // Background bar (full width, gray)
        let bg_left = cx - half_w;
        let bg_right = cx + half_w;
        let bg_front = cz + half_h;
        let bg_back = cz - half_h;
        
        vertices.push(Vertex::new([bg_left, cy, bg_front], bg_color, [0.0, 0.0]));
        vertices.push(Vertex::new([bg_right, cy, bg_front], bg_color, [1.0, 0.0]));
        vertices.push(Vertex::new([bg_right, cy, bg_back], bg_color, [1.0, 1.0]));
        vertices.push(Vertex::new([bg_left, cy, bg_back], bg_color, [0.0, 1.0]));
        indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
        
        // Fill bar (partial width based on progress, colored)
        if progress > 0.0 {
            let fill_right = bg_left + (width * progress);
            let fill_y = cy + 0.1; // Slightly above background
            
            let base = vertices.len() as u16;
            vertices.push(Vertex::new([bg_left, fill_y, bg_front], fill_color, [0.0, 0.0]));
            vertices.push(Vertex::new([fill_right, fill_y, bg_front], fill_color, [1.0, 0.0]));
            vertices.push(Vertex::new([fill_right, fill_y, bg_back], fill_color, [1.0, 1.0]));
            vertices.push(Vertex::new([bg_left, fill_y, bg_back], fill_color, [0.0, 1.0]));
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        
        Self::new(device, &vertices, &indices)
    }

    /// Create a lane (road) between two points
    /// Lies flat on XZ plane, slightly above ground
    pub fn lane(
        device: &Device,
        start: [f32; 2],  // [x, z]
        end: [f32; 2],    // [x, z]
        width: f32,
        y_height: f32,
        color: [f32; 3],
    ) -> Self {
        let dx = end[0] - start[0];
        let dz = end[1] - start[1];
        let length = (dx * dx + dz * dz).sqrt();
        
        if length < 0.001 {
            // Degenerate lane, return empty mesh
            return Self::new(device, &[], &[]);
        }
        
        // Perpendicular direction for width
        let perp_x = -dz / length * (width / 2.0);
        let perp_z = dx / length * (width / 2.0);
        
        // Four corners of the lane
        let v0 = [start[0] + perp_x, y_height, start[1] + perp_z];
        let v1 = [start[0] - perp_x, y_height, start[1] - perp_z];
        let v2 = [end[0] - perp_x, y_height, end[1] - perp_z];
        let v3 = [end[0] + perp_x, y_height, end[1] + perp_z];
        
        let vertices = [
            Vertex::new(v0, color, [0.0, 0.0]),
            Vertex::new(v1, color, [1.0, 0.0]),
            Vertex::new(v2, color, [1.0, 1.0]),
            Vertex::new(v3, color, [0.0, 1.0]),
        ];
        
        let indices = [0u16, 1, 2, 0, 2, 3];
        
        Self::new(device, &vertices, &indices)
    }

    /// Create markers along a lane for motion feedback
    /// Skips markers within exclusion_radius of start/end (capture zones)
    pub fn lane_markers(
        device: &Device,
        start: [f32; 2],
        end: [f32; 2],
        lane_width: f32,
        y_height: f32,
        marker_color: [f32; 3],
        spacing: f32,
        exclusion_radius: f32,
    ) -> Vec<Self> {
        let dx = end[0] - start[0];
        let dz = end[1] - start[1];
        let length = (dx * dx + dz * dz).sqrt();
        
        if length < spacing * 2.0 {
            return Vec::new();
        }
        
        let dir_x = dx / length;
        let dir_z = dz / length;
        
        // Perpendicular for lane edges
        let perp_x = -dir_z * (lane_width / 2.0 + 2.0);
        let perp_z = dir_x * (lane_width / 2.0 + 2.0);
        
        let num_markers = (length / spacing) as usize;
        let mut markers = Vec::new();
        
        for i in 0..=num_markers {
            let t = i as f32 / num_markers.max(1) as f32;
            let dist_from_start = length * t;
            let dist_from_end = length * (1.0 - t);
            
            // Skip markers too close to start or end (capture zones)
            if dist_from_start < exclusion_radius || dist_from_end < exclusion_radius {
                continue;
            }
            
            let center_x = start[0] + dx * t;
            let center_z = start[1] + dz * t;
            
            // Left edge marker
            let left_pos = [center_x + perp_x, y_height + 0.5, center_z + perp_z];
            markers.push(Self::cube_3d(device, left_pos, 1.5, marker_color));
            
            // Right edge marker
            let right_pos = [center_x - perp_x, y_height + 0.5, center_z - perp_z];
            markers.push(Self::cube_3d(device, right_pos, 1.5, marker_color));
        }
        
        markers
    }


    /// Create a horizontal ring (flat disc with hole) for capture points
    /// Lies flat on the XZ plane at the given Y height
    #[allow(dead_code)]
    pub fn ring(
        device: &Device,
        center: [f32; 3],
        outer_radius: f32,
        inner_radius: f32,
        _height: f32,
        segments: u32,
        color: [f32; 3],
    ) -> Self {
        Self::ring_progress(device, center, outer_radius, inner_radius, segments, color, color, 0.0)
    }

    /// Create a ring with progress indicator (circular loading bar)
    /// progress: 0.0 = all base_color, 1.0 = all fill_color
    /// Fills clockwise starting from the back (-Z direction)
    pub fn ring_progress(
        device: &Device,
        center: [f32; 3],
        outer_radius: f32,
        inner_radius: f32,
        segments: u32,
        base_color: [f32; 3],  // Gray (uncaptured)
        fill_color: [f32; 3],  // Blue (captured)
        progress: f32,         // 0.0 to 1.0
    ) -> Self {
        let [cx, cy, cz] = center;
        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        let progress = progress.clamp(0.0, 1.0);
        let fill_segments = (progress * segments as f32) as u32;

        // Create flat ring segments on XZ plane
        for i in 0..segments {
            // Start from the back (-Z) and go clockwise
            let angle0 = std::f32::consts::PI + (i as f32 / segments as f32) * std::f32::consts::TAU;
            let angle1 = std::f32::consts::PI + ((i + 1) as f32 / segments as f32) * std::f32::consts::TAU;

            let cos0 = angle0.cos();
            let sin0 = angle0.sin();
            let cos1 = angle1.cos();
            let sin1 = angle1.sin();

            // Vertices on XZ plane (Y = cy)
            let outer0 = [cx + outer_radius * cos0, cy, cz + outer_radius * sin0];
            let outer1 = [cx + outer_radius * cos1, cy, cz + outer_radius * sin1];
            let inner0 = [cx + inner_radius * cos0, cy, cz + inner_radius * sin0];
            let inner1 = [cx + inner_radius * cos1, cy, cz + inner_radius * sin1];

            // Choose color based on whether this segment is filled
            let color = if i < fill_segments { fill_color } else { base_color };

            let base = vertices.len() as u16;

            // Face visible from above
            vertices.push(Vertex::new(inner0, color, [0.0, 0.0]));
            vertices.push(Vertex::new(inner1, color, [1.0, 0.0]));
            vertices.push(Vertex::new(outer1, color, [1.0, 1.0]));
            vertices.push(Vertex::new(outer0, color, [0.0, 1.0]));
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }

        Self::new(device, &vertices, &indices)
    }


    /// Create a wall box (flat, wide box for obstacles)
    pub fn wall_box(
        device: &Device,
        min_x: f32,
        max_x: f32,
        min_z: f32,
        max_z: f32,
        height: f32,
        color: [f32; 3],
    ) -> Self {
        // Create a box from min to max, sitting on Y=0
        let positions = [
            [min_x, 0.0, min_z],    // 0: left-bottom-back
            [max_x, 0.0, min_z],    // 1: right-bottom-back
            [max_x, height, min_z], // 2: right-top-back
            [min_x, height, min_z], // 3: left-top-back
            [min_x, 0.0, max_z],    // 4: left-bottom-front
            [max_x, 0.0, max_z],    // 5: right-bottom-front
            [max_x, height, max_z], // 6: right-top-front
            [min_x, height, max_z], // 7: left-top-front
        ];

        let mut vertices = Vec::with_capacity(24);
        let mut indices = Vec::with_capacity(36);

        let faces = [
            ([0, 3, 2, 1], 0.5),  // Back
            ([4, 5, 6, 7], 0.8),  // Front
            ([0, 4, 7, 3], 0.6),  // Left
            ([1, 2, 6, 5], 0.6),  // Right
            ([3, 7, 6, 2], 1.0),  // Top
        ];

        for (face_corners, shade) in faces {
            let base_idx = vertices.len() as u16;
            let face_color = [color[0] * shade, color[1] * shade, color[2] * shade];

            for (i, &corner) in face_corners.iter().enumerate() {
                let tex = match i {
                    0 => [0.0, 1.0],
                    1 => [1.0, 1.0],
                    2 => [1.0, 0.0],
                    3 => [0.0, 0.0],
                    _ => unreachable!(),
                };
                vertices.push(Vertex::new(positions[corner], face_color, tex));
            }

            indices.extend_from_slice(&[
                base_idx, base_idx + 1, base_idx + 2,
                base_idx, base_idx + 2, base_idx + 3,
            ]);
        }

        Self::new(device, &vertices, &indices)
    }
    
    /// Create a simple triangle mesh (for cone flash effects)
    pub fn triangle(
        device: &Device,
        p0: [f32; 3],
        p1: [f32; 3],
        p2: [f32; 3],
        color: [f32; 3],
    ) -> Self {
        let vertices = vec![
            Vertex { position: p0, color, tex_coords: [0.0, 0.0] },
            Vertex { position: p1, color, tex_coords: [1.0, 0.0] },
            Vertex { position: p2, color, tex_coords: [0.5, 1.0] },
        ];
        let indices = vec![0, 1, 2];
        Self::new(device, &vertices, &indices)
    }
    
    /// Create a 3D line (thin quad) between two points
    pub fn line_3d(
        device: &Device,
        start: [f32; 3],
        end: [f32; 3],
        thickness: f32,
        color: [f32; 3],
    ) -> Self {
        // Calculate perpendicular direction for line width
        let dir = glam::Vec3::from_array(end) - glam::Vec3::from_array(start);
        let up = glam::Vec3::Y;
        let perp = dir.cross(up).normalize_or_zero() * (thickness / 2.0);
        
        let p0 = glam::Vec3::from_array(start) + perp;
        let p1 = glam::Vec3::from_array(start) - perp;
        let p2 = glam::Vec3::from_array(end) - perp;
        let p3 = glam::Vec3::from_array(end) + perp;
        
        let vertices = vec![
            Vertex { position: p0.to_array(), color, tex_coords: [0.0, 0.0] },
            Vertex { position: p1.to_array(), color, tex_coords: [0.0, 1.0] },
            Vertex { position: p2.to_array(), color, tex_coords: [1.0, 1.0] },
            Vertex { position: p3.to_array(), color, tex_coords: [1.0, 0.0] },
        ];
        let indices = vec![0, 1, 2, 0, 2, 3];
        Self::new(device, &vertices, &indices)
    }
}
