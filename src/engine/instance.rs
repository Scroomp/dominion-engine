//! GPU Instancing - Render many entities with single draw call
//!
//! Uses per-instance data (position, color, scale) to render
//! hundreds of entities with minimal GPU overhead.

use wgpu::{Buffer, BufferUsages, Device, Queue, RenderPass, RenderPipeline};
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use bytemuck::{Pod, Zeroable};

/// Per-instance data sent to GPU
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct InstanceData {
    /// Model matrix (4x4, row-major) - transforms base mesh to world position
    pub model: [[f32; 4]; 4],
    /// RGBA color for this instance
    pub color: [f32; 4],
}

impl InstanceData {
    /// Create instance data for a cube at position with color and scale
    pub fn new(position: [f32; 3], color: [f32; 3], scale: f32) -> Self {
        let [x, y, z] = position;
        Self {
            model: [
                [scale, 0.0,   0.0,   0.0],
                [0.0,   scale, 0.0,   0.0],
                [0.0,   0.0,   scale, 0.0],
                [x,     y,     z,     1.0],
            ],
            color: [color[0], color[1], color[2], 1.0],
        }
    }
    
    /// Create from position and color with default scale of 1.0
    pub fn from_pos_color(position: [f32; 3], color: [f32; 3]) -> Self {
        Self::new(position, color, 1.0)
    }
    
    /// Vertex buffer layout for instancing
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<InstanceData>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                // Model matrix row 0
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // Model matrix row 1
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // Model matrix row 2
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 5,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // Model matrix row 3
                wgpu::VertexAttribute {
                    offset: 48,
                    shader_location: 6,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // Color
                wgpu::VertexAttribute {
                    offset: 64,
                    shader_location: 7,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

/// Reusable instance buffer that can be updated each frame
pub struct InstanceBuffer {
    buffer: Buffer,
    capacity: usize,
    count: usize,
}

impl InstanceBuffer {
    /// Create a new instance buffer with initial capacity
    pub fn new(device: &Device, initial_capacity: usize) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Instance Buffer"),
            size: (initial_capacity * std::mem::size_of::<InstanceData>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        
        Self {
            buffer,
            capacity: initial_capacity,
            count: 0,
        }
    }
    
    /// Update buffer contents, reallocating if needed
    pub fn update(&mut self, device: &Device, queue: &Queue, instances: &[InstanceData]) {
        self.count = instances.len();
        
        if instances.is_empty() {
            return;
        }
        
        // Reallocate if buffer too small
        if instances.len() > self.capacity {
            // Double capacity or fit exactly, whichever is larger
            self.capacity = (self.capacity * 2).max(instances.len());
            self.buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Instance Buffer (resized)"),
                size: (self.capacity * std::mem::size_of::<InstanceData>()) as u64,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        
        // Write data to buffer
        queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(instances));
    }
    
    /// Get buffer slice for rendering
    pub fn slice(&self) -> wgpu::BufferSlice {
        self.buffer.slice(..)
    }
    
    /// Number of instances to draw
    pub fn count(&self) -> u32 {
        self.count as u32
    }
    
    /// Whether buffer has any instances
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// Unit cube mesh for instanced rendering (centered at origin, size 1x1x1)
pub struct UnitCube {
    vertex_buffer: Buffer,
    index_buffer: Buffer,
    num_indices: u32,
}

impl UnitCube {
    pub fn new(device: &Device) -> Self {
        // Unit cube vertices (positions only, color comes from instance)
        // Size 2x2x2 centered at origin, will be scaled by instance matrix
        let vertices: [[f32; 3]; 8] = [
            [-1.0, -1.0, -1.0], // 0
            [ 1.0, -1.0, -1.0], // 1
            [ 1.0,  1.0, -1.0], // 2
            [-1.0,  1.0, -1.0], // 3
            [-1.0, -1.0,  1.0], // 4
            [ 1.0, -1.0,  1.0], // 5
            [ 1.0,  1.0,  1.0], // 6
            [-1.0,  1.0,  1.0], // 7
        ];
        
        // Same indices as cube_3d but simplified
        let indices: [u16; 36] = [
            // Back
            0, 2, 1, 0, 3, 2,
            // Front
            4, 5, 6, 4, 6, 7,
            // Left
            0, 4, 7, 0, 7, 3,
            // Right
            1, 2, 6, 1, 6, 5,
            // Bottom
            0, 1, 5, 0, 5, 4,
            // Top
            3, 7, 6, 3, 6, 2,
        ];
        
        let vertex_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("Unit Cube Vertex Buffer"),
            contents: bytemuck::cast_slice(&vertices),
            usage: BufferUsages::VERTEX,
        });
        
        let index_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("Unit Cube Index Buffer"),
            contents: bytemuck::cast_slice(&indices),
            usage: BufferUsages::INDEX,
        });
        
        Self {
            vertex_buffer,
            index_buffer,
            num_indices: indices.len() as u32,
        }
    }
    
    /// Bind this mesh and draw all instances
    pub fn draw_instanced<'a>(&'a self, render_pass: &mut RenderPass<'a>, instances: &'a InstanceBuffer) {
        if instances.is_empty() {
            return;
        }
        
        render_pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        render_pass.set_vertex_buffer(1, instances.slice());
        render_pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint16);
        render_pass.draw_indexed(0..self.num_indices, 0, 0..instances.count());
    }
}
