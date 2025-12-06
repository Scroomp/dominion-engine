//! Depth Buffer - Manages depth/stencil textures for 3D rendering
//!
//! Required for proper z-ordering so closer objects occlude farther ones.

use wgpu::{
    Device, Extent3d, Texture, TextureDescriptor, TextureDimension, TextureFormat,
    TextureUsages, TextureView, TextureViewDescriptor,
};

/// Depth buffer format - 32-bit float depth
pub const DEPTH_FORMAT: TextureFormat = TextureFormat::Depth32Float;

/// Manages the depth texture and view
pub struct DepthBuffer {
    /// The depth texture
    #[allow(dead_code)]
    pub texture: Texture,
    /// View into the depth texture
    pub view: TextureView,
}

impl DepthBuffer {
    /// Create a new depth buffer for the given size
    pub fn new(device: &Device, width: u32, height: u32) -> Self {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("Depth Texture"),
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let view = texture.create_view(&TextureViewDescriptor::default());

        Self { texture, view }
    }

    /// Resize the depth buffer
    pub fn resize(&mut self, device: &Device, width: u32, height: u32) {
        *self = Self::new(device, width, height);
    }
}
