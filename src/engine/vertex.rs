//! Vertex - Vertex format definitions for rendering
//!
//! Defines the data structure for vertices and how they map to shader inputs.

use bytemuck::{Pod, Zeroable};

/// A vertex with position, color, and texture coordinates
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Vertex {
    /// Position in 3D space (x, y, z)
    pub position: [f32; 3],
    /// RGB color
    pub color: [f32; 3],
    /// Texture coordinates (u, v)
    pub tex_coords: [f32; 2],
}

impl Vertex {
    /// Describe the vertex buffer layout for wgpu
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                // Position at location 0
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                // Color at location 1
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 3]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
                // Texture coords at location 2
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 6]>() as wgpu::BufferAddress,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
            ],
        }
    }
    
    /// Create a new vertex
    pub fn new(position: [f32; 3], color: [f32; 3], tex_coords: [f32; 2]) -> Self {
        Self { position, color, tex_coords }
    }
}

/// Create a textured quad (4 vertices, for use with index buffer)
pub fn create_quad(
    center: [f32; 3],
    half_width: f32,
    half_height: f32,
    color: [f32; 3],
) -> ([Vertex; 4], [u16; 6]) {
    let [cx, cy, cz] = center;
    
    let vertices = [
        // Bottom-left
        Vertex::new(
            [cx - half_width, cy - half_height, cz],
            color,
            [0.0, 1.0],
        ),
        // Bottom-right
        Vertex::new(
            [cx + half_width, cy - half_height, cz],
            color,
            [1.0, 1.0],
        ),
        // Top-right
        Vertex::new(
            [cx + half_width, cy + half_height, cz],
            color,
            [1.0, 0.0],
        ),
        // Top-left
        Vertex::new(
            [cx - half_width, cy + half_height, cz],
            color,
            [0.0, 0.0],
        ),
    ];
    
    // Two triangles: 0-1-2 and 0-2-3
    let indices = [0, 1, 2, 0, 2, 3];
    
    (vertices, indices)
}

/// Create a simple ground plane for the game map
pub fn create_ground_plane(size: f32, color: [f32; 3]) -> ([Vertex; 4], [u16; 6]) {
    create_quad([0.0, 0.0, 0.0], size / 2.0, size / 2.0, color)
}

/// Create a colored cube (for debugging/placeholder objects)
pub fn create_cube(center: [f32; 3], half_size: f32, color: [f32; 3]) -> (Vec<Vertex>, Vec<u16>) {
    let [cx, cy, cz] = center;
    let s = half_size;
    
    // 8 corners of the cube
    let positions = [
        [cx - s, cy - s, cz - s], // 0: back-bottom-left
        [cx + s, cy - s, cz - s], // 1: back-bottom-right
        [cx + s, cy + s, cz - s], // 2: back-top-right
        [cx - s, cy + s, cz - s], // 3: back-top-left
        [cx - s, cy - s, cz + s], // 4: front-bottom-left
        [cx + s, cy - s, cz + s], // 5: front-bottom-right
        [cx + s, cy + s, cz + s], // 6: front-top-right
        [cx - s, cy + s, cz + s], // 7: front-top-left
    ];
    
    // Each face has 4 vertices with proper normals (we reuse corners)
    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    
    // Face definitions: (corner indices, face color modifier)
    let faces = [
        ([0, 1, 2, 3], 0.6),  // Back face
        ([5, 4, 7, 6], 1.0),  // Front face
        ([4, 0, 3, 7], 0.7),  // Left face
        ([1, 5, 6, 2], 0.7),  // Right face
        ([4, 5, 1, 0], 0.5),  // Bottom face
        ([3, 2, 6, 7], 0.9),  // Top face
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
        
        // Two triangles per face
        indices.extend_from_slice(&[
            base_idx, base_idx + 1, base_idx + 2,
            base_idx, base_idx + 2, base_idx + 3,
        ]);
    }
    
    (vertices, indices)
}
