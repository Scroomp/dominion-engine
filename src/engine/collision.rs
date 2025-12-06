//! Collision - Simple AABB collision detection
//!
//! Provides basic axis-aligned bounding box collision for gameplay.

use glam::Vec3;

/// Axis-Aligned Bounding Box for collision detection
#[derive(Debug, Clone, Copy)]
pub struct AABB {
    /// Minimum corner (x, z) - we ignore Y for top-down collision
    pub min: (f32, f32),
    /// Maximum corner (x, z)
    pub max: (f32, f32),
}

impl AABB {
    /// Create a new AABB from center position and half-extents
    pub fn from_center(center: Vec3, half_width: f32, half_depth: f32) -> Self {
        Self {
            min: (center.x - half_width, center.z - half_depth),
            max: (center.x + half_width, center.z + half_depth),
        }
    }

    /// Create a new AABB from min/max coordinates
    pub fn new(min_x: f32, min_z: f32, max_x: f32, max_z: f32) -> Self {
        Self {
            min: (min_x, min_z),
            max: (max_x, max_z),
        }
    }

    /// Check if this AABB overlaps with another
    pub fn intersects(&self, other: &AABB) -> bool {
        self.min.0 < other.max.0
            && self.max.0 > other.min.0
            && self.min.1 < other.max.1
            && self.max.1 > other.min.1
    }

    /// Check if a point is inside this AABB
    pub fn contains_point(&self, x: f32, z: f32) -> bool {
        x >= self.min.0 && x <= self.max.0 && z >= self.min.1 && z <= self.max.1
    }
}

/// A wall with collision
pub struct Wall {
    /// Wall's bounding box
    pub aabb: AABB,
}

impl Wall {
    pub fn new(min_x: f32, min_z: f32, max_x: f32, max_z: f32) -> Self {
        Self {
            aabb: AABB::new(min_x, min_z, max_x, max_z),
        }
    }
}

/// Create walls for a plus-shaped obstacle at the center
pub fn create_plus_walls(center_x: f32, center_z: f32, arm_length: f32, arm_width: f32) -> Vec<Wall> {
    let half_width = arm_width / 2.0;
    let half_length = arm_length / 2.0;

    vec![
        // Horizontal bar of the plus
        Wall::new(
            center_x - half_length,
            center_z - half_width,
            center_x + half_length,
            center_z + half_width,
        ),
        // Vertical bar of the plus
        Wall::new(
            center_x - half_width,
            center_z - half_length,
            center_x + half_width,
            center_z + half_length,
        ),
    ]
}

/// Check if player would collide with any walls after moving
/// Returns the resolved position (sliding along walls)
pub fn resolve_collision(
    player_pos: Vec3,
    new_pos: Vec3,
    player_radius: f32,
    walls: &[Wall],
) -> Vec3 {
    let mut result = new_pos;

    // Create player AABB at new position
    let player_aabb = AABB::from_center(result, player_radius, player_radius);

    for wall in walls {
        if player_aabb.intersects(&wall.aabb) {
            // Calculate overlap on each axis
            let overlap_x_pos = wall.aabb.max.0 - (result.x - player_radius);
            let overlap_x_neg = (result.x + player_radius) - wall.aabb.min.0;
            let overlap_z_pos = wall.aabb.max.1 - (result.z - player_radius);
            let overlap_z_neg = (result.z + player_radius) - wall.aabb.min.1;

            // Find minimum overlap to push out
            let min_overlap_x = overlap_x_pos.min(overlap_x_neg);
            let min_overlap_z = overlap_z_pos.min(overlap_z_neg);

            // Push out on the axis with least overlap
            if min_overlap_x < min_overlap_z {
                if overlap_x_pos < overlap_x_neg {
                    result.x = wall.aabb.max.0 + player_radius;
                } else {
                    result.x = wall.aabb.min.0 - player_radius;
                }
            } else {
                if overlap_z_pos < overlap_z_neg {
                    result.z = wall.aabb.max.1 + player_radius;
                } else {
                    result.z = wall.aabb.min.1 - player_radius;
                }
            }
        }
    }

    result
}

/// Check if entities are within a cone area
/// Returns indices of entities that are hit
/// 
/// Arguments:
/// - origin: Starting point of the cone
/// - direction: Normalized direction the cone faces (XZ plane)
/// - half_angle_degrees: Half of the cone's total angle
/// - range: Maximum distance of the cone
/// - entities: List of (position, radius) tuples
pub fn entities_in_cone(
    origin: Vec3,
    direction: Vec3,
    half_angle_degrees: f32,
    range: f32,
    entities: &[(Vec3, f32)],
) -> Vec<usize> {
    let cos_threshold = (half_angle_degrees * std::f32::consts::PI / 180.0).cos();
    let dir_2d = glam::Vec2::new(direction.x, direction.z).normalize_or_zero();
    
    entities
        .iter()
        .enumerate()
        .filter_map(|(i, (pos, radius))| {
            let to_entity = glam::Vec2::new(pos.x - origin.x, pos.z - origin.z);
            let dist = to_entity.length();
            
            // Check range (include entity radius)
            if dist > range + radius {
                return None;
            }
            
            // Check angle (entities at origin always hit)
            if dist < 0.01 {
                return Some(i);
            }
            
            let to_entity_norm = to_entity / dist;
            let dot = dir_2d.dot(to_entity_norm);
            
            // Include some margin for entity radius (widen cone slightly at edge)
            let effective_cos = dot - (radius / dist).min(0.2);
            
            if effective_cos >= cos_threshold {
                Some(i)
            } else {
                None
            }
        })
        .collect()
}

/// Check if entities are within a radius of a point
/// Returns indices of entities that are hit
pub fn entities_in_radius(
    center: Vec3,
    radius: f32,
    entities: &[(Vec3, f32)],
) -> Vec<usize> {
    entities
        .iter()
        .enumerate()
        .filter_map(|(i, (pos, entity_radius))| {
            let dist_xz = glam::Vec2::new(pos.x - center.x, pos.z - center.z).length();
            if dist_xz <= radius + entity_radius {
                Some(i)
            } else {
                None
            }
        })
        .collect()
}
