//! GPU Renderer - Handles all GPU operations via wgpu
//!
//! This is the core rendering abstraction that initializes the GPU
//! and provides methods for rendering frames with depth testing.

use std::sync::Arc;
use wgpu::{
    Backends, Device, DeviceDescriptor, Features, Instance, InstanceDescriptor, Limits,
    MemoryHints, PowerPreference, PresentMode, Queue, RequestAdapterOptions, Surface,
    SurfaceConfiguration, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use winit::window::Window;

use super::depth::DepthBuffer;

/// Holds all GPU state and provides rendering methods
pub struct Renderer {
    /// The wgpu instance - entry point to the API
    #[allow(dead_code)]
    instance: Instance,
    /// The rendering surface (backed by the window)
    surface: Surface<'static>,
    /// The logical GPU device
    device: Device,
    /// Command queue for submitting work to GPU
    queue: Queue,
    /// Surface configuration (format, size, present mode)
    config: SurfaceConfiguration,
    /// Current surface dimensions
    size: (u32, u32),
    /// Clear color for the background
    clear_color: wgpu::Color,
    /// Depth buffer for 3D rendering
    depth_buffer: DepthBuffer,
}

impl Renderer {
    /// Create a new Renderer attached to the given window
    pub fn new(window: Arc<Window>) -> Self {
        pollster::block_on(Self::new_async(window))
    }

    async fn new_async(window: Arc<Window>) -> Self {
        let size = window.inner_size();
        let size = (size.width.max(1), size.height.max(1));

        log::info!("Initializing renderer with size: {}x{}", size.0, size.1);

        // Create wgpu instance with all available backends
        let instance = Instance::new(&InstanceDescriptor {
            backends: Backends::all(),
            ..Default::default()
        });

        // Create the surface from the window
        let surface = instance
            .create_surface(window)
            .expect("Failed to create surface from window");

        // Request an adapter (physical GPU)
        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                power_preference: PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .expect("Failed to find suitable GPU adapter");

        log::info!("Using GPU: {:?}", adapter.get_info().name);

        // Request a device (logical GPU) and command queue
        let (device, queue) = adapter
            .request_device(
                &DeviceDescriptor {
                    label: Some("Main Device"),
                    required_features: Features::empty(),
                    required_limits: Limits::default(),
                    memory_hints: MemoryHints::default(),
                },
                None,
            )
            .await
            .expect("Failed to create GPU device");

        // Get the preferred surface format
        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .find(|f| f.is_srgb())
            .copied()
            .unwrap_or(surface_caps.formats[0]);

        log::info!("Surface format: {:?}", surface_format);

        // Configure the surface
        let config = SurfaceConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.0,
            height: size.1,
            present_mode: PresentMode::AutoVsync,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        // Create depth buffer
        let depth_buffer = DepthBuffer::new(&device, size.0, size.1);

        // Dark navy blue background
        let clear_color = wgpu::Color {
            r: 0.05,
            g: 0.05,
            b: 0.12,
            a: 1.0,
        };

        log::info!("Renderer initialized with depth buffer");

        Self {
            instance,
            surface,
            device,
            queue,
            config,
            size,
            clear_color,
            depth_buffer,
        }
    }

    /// Handle window resize
    pub fn resize(&mut self, new_size: (u32, u32)) {
        if new_size.0 > 0 && new_size.1 > 0 {
            self.size = new_size;
            self.config.width = new_size.0;
            self.config.height = new_size.1;
            self.surface.configure(&self.device, &self.config);
            self.depth_buffer.resize(&self.device, new_size.0, new_size.1);
            log::debug!("Resized to {}x{}", new_size.0, new_size.1);
        }
    }

    /// Get current render size
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Get the surface texture format
    pub fn format(&self) -> TextureFormat {
        self.config.format
    }

    /// Get a reference to the device
    pub fn device(&self) -> &Device {
        &self.device
    }

    /// Get a reference to the queue
    pub fn queue(&self) -> &Queue {
        &self.queue
    }
    
    /// Get the surface texture format
    pub fn surface_format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    /// Render meshes using the provided pipeline with depth testing
    pub fn render_meshes(
        &mut self,
        pipeline: &super::BasicPipeline,
        meshes: &[&super::Mesh],
    ) -> Result<(), wgpu::SurfaceError> {
        let output = self.surface.get_current_texture()?;
        let view = output.texture.create_view(&TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Mesh Render Encoder"),
            });

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Mesh Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                // Attach depth buffer
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_buffer.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            // Set the pipeline and camera bind group
            render_pass.set_pipeline(&pipeline.pipeline);
            render_pass.set_bind_group(0, &pipeline.camera_bind_group, &[]);

            // Draw each mesh
            for mesh in meshes {
                render_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                render_pass
                    .set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint16);
                render_pass.draw_indexed(0..mesh.num_indices, 0, 0..1);
            }
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();
        Ok(())
    }
    
    /// Render 3D meshes then overlay HUD elements
    pub fn render_with_hud(
        &mut self,
        pipeline: &super::BasicPipeline,
        meshes: &[&super::Mesh],
        hud_pipeline: &super::hud::HudPipeline,
        hud_mesh: &super::hud::HudMesh,
    ) -> Result<(), wgpu::SurfaceError> {
        let output = self.surface.get_current_texture()?;
        let view = output.texture.create_view(&TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Combined Render Encoder"),
            });

        // First pass: 3D scene with depth
        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3D Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_buffer.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            render_pass.set_pipeline(&pipeline.pipeline);
            render_pass.set_bind_group(0, &pipeline.camera_bind_group, &[]);

            for mesh in meshes {
                render_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                render_pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint16);
                render_pass.draw_indexed(0..mesh.num_indices, 0, 0..1);
            }
        }

        // Second pass: HUD overlay (no depth, no clear)
        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("HUD Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,  // Don't clear, overlay on top
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,  // No depth for HUD
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            render_pass.set_pipeline(hud_pipeline.pipeline());
            hud_mesh.render(&mut render_pass);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();
        Ok(())
    }
    
    /// Render complete scene: basic meshes + instanced entities + HUD
    pub fn render_scene(
        &mut self,
        basic_pipeline: &super::BasicPipeline,
        meshes: &[&super::Mesh],
        instanced_pipeline: &super::pipeline::InstancedPipeline,
        unit_cube: &super::instance::UnitCube,
        minion_instances: &super::instance::InstanceBuffer,
        projectile_instances: &super::instance::InstanceBuffer,
        hud_pipeline: &super::hud::HudPipeline,
        hud_mesh: &super::hud::HudMesh,
    ) -> Result<(), wgpu::SurfaceError> {
        let output = self.surface.get_current_texture()?;
        let view = output.texture.create_view(&TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Scene Render Encoder"),
            });

        // First pass: 3D scene with depth
        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3D Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_buffer.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            // Draw basic meshes (ground, walls, health bars, etc)
            render_pass.set_pipeline(&basic_pipeline.pipeline);
            render_pass.set_bind_group(0, &basic_pipeline.camera_bind_group, &[]);
            for mesh in meshes {
                render_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                render_pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint16);
                render_pass.draw_indexed(0..mesh.num_indices, 0, 0..1);
            }
            
            // Draw instanced entities (minions, projectiles)
            render_pass.set_pipeline(&instanced_pipeline.pipeline);
            render_pass.set_bind_group(0, &instanced_pipeline.camera_bind_group, &[]);
            
            // Draw minions
            unit_cube.draw_instanced(&mut render_pass, minion_instances);
            
            // Draw projectiles
            unit_cube.draw_instanced(&mut render_pass, projectile_instances);
        }

        // Second pass: HUD overlay (no depth, no clear)
        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("HUD Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            render_pass.set_pipeline(hud_pipeline.pipeline());
            hud_mesh.render(&mut render_pass);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();
        Ok(())
    }

    /// Set the clear/background color
    #[allow(dead_code)]
    pub fn set_clear_color(&mut self, r: f64, g: f64, b: f64) {
        self.clear_color = wgpu::Color { r, g, b, a: 1.0 };
    }
}
