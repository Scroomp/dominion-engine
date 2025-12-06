//! Projectile System - Traveling skillshot projectiles
//!
//! Handles creation, movement, collision detection, and
//! cleanup of projectiles fired by abilities.

use glam::Vec3;
use super::entity::{EntityId, Team};
use super::ability::SkillshotConfig;

/// A traveling projectile in the game
#[derive(Debug, Clone)]
pub struct Projectile {
    pub id: EntityId,
    pub owner_id: EntityId,
    pub team: Team,
    pub origin: Vec3,
    pub position: Vec3,
    pub direction: Vec3,
    pub speed: f32,
    pub range: f32,
    pub width: f32,
    pub damage: f32,
    pub piercing: bool,
    pub hit_targets: Vec<EntityId>,
    pub distance_traveled: f32,
    pub is_active: bool,
}

impl Projectile {
    pub fn new(
        id: EntityId,
        owner_id: EntityId,
        team: Team,
        origin: Vec3,
        direction: Vec3,
        config: &SkillshotConfig,
    ) -> Self {
        let direction = if direction.length_squared() > 0.001 {
            direction.normalize()
        } else {
            Vec3::new(0.0, 0.0, -1.0)  // Default forward
        };
        
        Self {
            id,
            owner_id,
            team,
            origin,
            position: origin,
            direction,
            speed: config.speed,
            range: config.range,
            width: config.width,
            damage: config.damage,
            piercing: config.piercing,
            hit_targets: Vec::new(),
            distance_traveled: 0.0,
            is_active: true,
        }
    }
    
    /// Update projectile position
    /// Returns false if projectile should be removed
    pub fn update(&mut self, dt: f32) -> bool {
        if !self.is_active {
            return false;
        }
        
        let move_dist = self.speed * dt;
        self.position += self.direction * move_dist;
        self.distance_traveled += move_dist;
        
        // Check if exceeded range
        if self.distance_traveled >= self.range {
            self.is_active = false;
            return false;
        }
        
        true
    }
    
    /// Check collision with a target at given position and radius
    pub fn check_hit(&self, target_id: EntityId, target_pos: Vec3, target_radius: f32) -> bool {
        if !self.is_active {
            return false;
        }
        
        // Don't hit same target twice
        if self.hit_targets.contains(&target_id) {
            return false;
        }
        
        // Don't hit owner
        if target_id == self.owner_id {
            return false;
        }
        
        // Simple distance check (projectile width + target radius)
        let dist = (target_pos - self.position).length();
        dist < self.width + target_radius
    }
    
    /// Register a hit on a target
    pub fn register_hit(&mut self, target_id: EntityId) {
        self.hit_targets.push(target_id);
        
        // If not piercing, deactivate after first hit
        if !self.piercing {
            self.is_active = false;
        }
    }
}

/// Manager for all active projectiles
#[derive(Debug, Default)]
pub struct ProjectileManager {
    pub projectiles: Vec<Projectile>,
}

impl ProjectileManager {
    pub fn new() -> Self {
        Self {
            projectiles: Vec::new(),
        }
    }
    
    pub fn spawn(&mut self, projectile: Projectile) {
        self.projectiles.push(projectile);
    }
    
    /// Update all projectiles, removing dead ones
    pub fn update(&mut self, dt: f32) {
        for proj in &mut self.projectiles {
            proj.update(dt);
        }
        
        // Remove inactive projectiles
        self.projectiles.retain(|p| p.is_active);
    }
    
    pub fn iter(&self) -> impl Iterator<Item = &Projectile> {
        self.projectiles.iter()
    }
    
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Projectile> {
        self.projectiles.iter_mut()
    }
}
