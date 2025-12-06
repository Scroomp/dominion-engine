//! HUD System - Screen-space 2D overlay rendering
//!
//! Provides orthographic projection for UI elements that stay fixed on screen.

use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingType, Buffer, BufferBindingType, BufferDescriptor, BufferUsages,
    ColorTargetState, ColorWrites, Device, FragmentState, FrontFace, MultisampleState,
    PipelineLayoutDescriptor, PolygonMode, PrimitiveState, PrimitiveTopology, Queue,
    RenderPass, RenderPipeline, RenderPipelineDescriptor, ShaderModuleDescriptor, ShaderSource,
    ShaderStages, TextureFormat, VertexState,
};
use bytemuck::{Pod, Zeroable};

/// Screen-space vertex for HUD elements
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct HudVertex {
    pub position: [f32; 2],  // Screen position (0-1 normalized)
    pub color: [f32; 4],     // RGBA color
}

impl HudVertex {
    const ATTRIBS: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![
        0 => Float32x2,  // position
        1 => Float32x4,  // color
    ];

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<HudVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBS,
        }
    }
}

/// A HUD element (rectangle) in screen space
pub struct HudRect {
    pub x: f32,       // Left position (0.0 = left edge, 1.0 = right edge)
    pub y: f32,       // Top position (0.0 = top edge, 1.0 = bottom edge)
    pub width: f32,   // Width in screen fraction
    pub height: f32,  // Height in screen fraction
    pub color: [f32; 4],
}

impl HudRect {
    pub fn new(x: f32, y: f32, width: f32, height: f32, color: [f32; 3]) -> Self {
        Self {
            x, y, width, height,
            color: [color[0], color[1], color[2], 1.0],
        }
    }
    
    /// Convert to vertices (2 triangles = 6 vertices)
    pub fn to_vertices(&self) -> [HudVertex; 6] {
        // Convert from 0-1 screen coords to -1 to 1 clip coords
        let left = self.x * 2.0 - 1.0;
        let right = (self.x + self.width) * 2.0 - 1.0;
        let top = 1.0 - self.y * 2.0;  // Y is inverted
        let bottom = 1.0 - (self.y + self.height) * 2.0;
        
        let tl = HudVertex { position: [left, top], color: self.color };
        let tr = HudVertex { position: [right, top], color: self.color };
        let bl = HudVertex { position: [left, bottom], color: self.color };
        let br = HudVertex { position: [right, bottom], color: self.color };
        
        [tl, tr, bl, tr, br, bl]  // Two triangles
    }
}

/// HUD render pipeline for 2D overlays
pub struct HudPipeline {
    pipeline: RenderPipeline,
}

impl HudPipeline {
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        // Simple 2D shader for HUD
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("HUD Shader"),
            source: ShaderSource::Wgsl(include_str!("../shaders/hud.wgsl").into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("HUD Pipeline Layout"),
            bind_group_layouts: &[],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("HUD Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[HudVertex::desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: PrimitiveState {
                topology: PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: FrontFace::Ccw,
                cull_mode: None,  // No culling for 2D
                polygon_mode: PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,  // No depth for HUD
            multisample: MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        Self { pipeline }
    }
    
    pub fn pipeline(&self) -> &RenderPipeline {
        &self.pipeline
    }
}

/// HUD mesh for rendering
pub struct HudMesh {
    vertex_buffer: Buffer,
    vertex_count: u32,
}

impl HudMesh {
    pub fn from_rects(device: &Device, rects: &[HudRect]) -> Self {
        let vertices: Vec<HudVertex> = rects.iter()
            .flat_map(|r| r.to_vertices())
            .collect();
        
        let vertex_buffer = device.create_buffer(&BufferDescriptor {
            label: Some("HUD Vertex Buffer"),
            size: (vertices.len() * std::mem::size_of::<HudVertex>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        
        Self {
            vertex_buffer,
            vertex_count: vertices.len() as u32,
        }
    }
    
    /// Create from vertices directly
    pub fn from_vertices(device: &Device, queue: &Queue, vertices: &[HudVertex]) -> Self {
        use wgpu::util::{DeviceExt, BufferInitDescriptor};
        
        let vertex_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("HUD Vertex Buffer"),
            contents: bytemuck::cast_slice(vertices),
            usage: BufferUsages::VERTEX,
        });
        
        Self {
            vertex_buffer,
            vertex_count: vertices.len() as u32,
        }
    }
    
    pub fn render<'a>(&'a self, render_pass: &mut RenderPass<'a>) {
        render_pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        render_pass.draw(0..self.vertex_count, 0..1);
    }
}

/// Progress bar for HUD (health, score, etc)
pub fn create_progress_bar(
    x: f32, y: f32, 
    width: f32, height: f32,
    progress: f32,  // 0.0 to 1.0
    bg_color: [f32; 3],
    fill_color: [f32; 3],
) -> Vec<HudRect> {
    let progress = progress.clamp(0.0, 1.0);
    vec![
        // Background
        HudRect::new(x, y, width, height, bg_color),
        // Fill (progress portion)
        HudRect::new(x, y, width * progress, height, fill_color),
    ]
}

/// Create score bar that fills from left
pub fn create_left_score_bar(x: f32, y: f32, width: f32, height: f32, progress: f32) -> Vec<HudRect> {
    create_progress_bar(x, y, width, height, progress, [0.1, 0.1, 0.3], [0.2, 0.5, 0.9])
}

/// Create score bar that fills from right
pub fn create_right_score_bar(x: f32, y: f32, width: f32, height: f32, progress: f32) -> Vec<HudRect> {
    let progress = progress.clamp(0.0, 1.0);
    let bg = HudRect::new(x, y, width, height, [0.3, 0.1, 0.1]);
    // Fill from right side
    let fill_width = width * progress;
    let fill_x = x + width - fill_width;
    let fill = HudRect::new(fill_x, y, fill_width, height, [0.9, 0.2, 0.2]);
    vec![bg, fill]
}

/// Create player health bar
pub fn create_health_bar(x: f32, y: f32, width: f32, height: f32, progress: f32) -> Vec<HudRect> {
    create_progress_bar(x, y, width, height, progress, [0.2, 0.1, 0.1], [0.2, 0.8, 0.2])
}

/// Create ability cooldown indicator
pub fn create_cooldown_icon(x: f32, y: f32, size: f32, cooldown_remaining: f32, key_color: [f32; 3]) -> Vec<HudRect> {
    let cooldown = cooldown_remaining.clamp(0.0, 1.0);
    vec![
        // Background (dark)
        HudRect::new(x, y, size, size, [0.15, 0.15, 0.15]),
        // Ready portion (fills up as cooldown completes)
        HudRect::new(x, y + size * cooldown, size, size * (1.0 - cooldown), key_color),
        // Border (thin outline)
        HudRect::new(x, y, size, 0.003, [0.5, 0.5, 0.5]),  // Top
        HudRect::new(x, y + size - 0.003, size, 0.003, [0.5, 0.5, 0.5]),  // Bottom
        HudRect::new(x, y, 0.002, size, [0.5, 0.5, 0.5]),  // Left
        HudRect::new(x + size - 0.002, y, 0.002, size, [0.5, 0.5, 0.5]),  // Right
    ]
}
