//! Camera - 3D perspective camera for MOBA gameplay
//!
//! Provides view and projection matrices for rendering the game world
//! from an angled top-down perspective (like League of Legends).

use glam::{Mat4, Vec3};

/// Camera projection type
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Projection {
    /// Perspective projection (3D depth)
    Perspective { fov_degrees: f32 },
    /// Orthographic projection (no depth distortion)
    Orthographic { zoom: f32 },
}

/// 3D camera with configurable projection
pub struct Camera {
    /// Camera position in world space
    pub position: Vec3,
    /// Point the camera looks at
    pub target: Vec3,
    /// Up vector
    up: Vec3,
    /// Projection type
    projection: Projection,
    /// Aspect ratio (width / height)
    aspect: f32,
    /// Near clipping plane
    near: f32,
    /// Far clipping plane
    far: f32,
    /// Camera angle from vertical (0 = top-down, 90 = horizontal)
    pitch_degrees: f32,
    /// Camera rotation around target (yaw)
    yaw_degrees: f32,
    /// Distance from target
    distance: f32,
}

impl Camera {
    /// Create a new MOBA-style camera (angled perspective view)
    ///
    /// # Arguments
    /// * `target` - Point to look at (typically player or map center)
    /// * `distance` - Distance from target
    /// * `pitch_degrees` - Angle from vertical (60 = typical MOBA angle)
    /// * `aspect` - Aspect ratio (width / height)
    pub fn new_moba(target: Vec3, distance: f32, pitch_degrees: f32, aspect: f32) -> Self {
        let mut camera = Self {
            position: Vec3::ZERO,
            target,
            up: Vec3::Y,
            projection: Projection::Perspective { fov_degrees: 45.0 },
            aspect,
            near: 0.1,
            far: 1000.0,
            pitch_degrees,
            yaw_degrees: 0.0,
            distance,
        };
        camera.update_position();
        camera
    }

    /// Create a top-down orthographic camera (original style)
    #[allow(dead_code)]
    pub fn new_topdown(target: Vec3, height: f32, zoom: f32, aspect: f32) -> Self {
        Self {
            position: Vec3::new(target.x, target.y, height),
            target,
            up: Vec3::Y,
            projection: Projection::Orthographic { zoom },
            aspect,
            near: 0.1,
            far: 1000.0,
            pitch_degrees: 0.0,
            yaw_degrees: 0.0,
            distance: height,
        }
    }

    /// Update camera position based on target, distance, pitch, and yaw
    pub fn update_position(&mut self) {
        let pitch_rad = self.pitch_degrees.to_radians();
        let yaw_rad = self.yaw_degrees.to_radians();

        // Calculate position relative to target
        // Pitch: 0 = directly above, 90 = horizontal
        // Camera is BEHIND the player (+Z offset) looking forward (-Z)
        let horizontal_dist = self.distance * pitch_rad.sin();
        let vertical_dist = self.distance * pitch_rad.cos();

        self.position = Vec3::new(
            self.target.x + horizontal_dist * yaw_rad.sin(),
            self.target.y + vertical_dist,
            self.target.z + horizontal_dist * yaw_rad.cos(),  // + instead of -
        );
    }

    /// Set camera to follow a target position
    pub fn follow(&mut self, target: Vec3) {
        self.target = target;
        self.update_position();
    }

    /// Update aspect ratio when window resizes
    pub fn set_aspect(&mut self, aspect: f32) {
        self.aspect = aspect;
    }

    /// Pan camera target by a delta (moves both target and camera)
    pub fn pan(&mut self, dx: f32, dz: f32) {
        self.target.x += dx;
        self.target.z += dz;
        self.update_position();
    }

    /// Zoom by adjusting distance
    pub fn zoom_by(&mut self, factor: f32) {
        self.distance = (self.distance * factor).clamp(20.0, 200.0);
        self.update_position();
    }

    /// Rotate camera around target
    #[allow(dead_code)]
    pub fn rotate(&mut self, yaw_delta: f32) {
        self.yaw_degrees = (self.yaw_degrees + yaw_delta) % 360.0;
        self.update_position();
    }

    /// Get the view matrix (world -> camera space)
    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_at_rh(self.position, self.target, self.up)
    }

    /// Get the projection matrix (camera -> clip space)
    pub fn projection_matrix(&self) -> Mat4 {
        match self.projection {
            Projection::Perspective { fov_degrees } => {
                Mat4::perspective_rh(
                    fov_degrees.to_radians(),
                    self.aspect,
                    self.near,
                    self.far,
                )
            }
            Projection::Orthographic { zoom } => {
                let half_height = zoom;
                let half_width = half_height * self.aspect;
                Mat4::orthographic_rh(
                    -half_width,
                    half_width,
                    -half_height,
                    half_height,
                    self.near,
                    self.far,
                )
            }
        }
    }

    /// Get the combined view-projection matrix
    pub fn view_projection_matrix(&self) -> Mat4 {
        self.projection_matrix() * self.view_matrix()
    }
}

/// Uniform buffer data for camera (std140 layout)
#[repr(C)]
#[derive(Debug, Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CameraUniform {
    /// Combined view-projection matrix
    pub view_proj: [[f32; 4]; 4],
}

impl CameraUniform {
    pub fn new() -> Self {
        Self {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
        }
    }

    pub fn update(&mut self, camera: &Camera) {
        self.view_proj = camera.view_projection_matrix().to_cols_array_2d();
    }
}

impl Default for CameraUniform {
    fn default() -> Self {
        Self::new()
    }
}
