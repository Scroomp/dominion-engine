//! Unit System - Shared behavior for players and minions
//!
//! Units are entities that can move, attack, and interact with
//! capture points. Both players and minions implement Unit.

use glam::Vec3;
use super::entity::{EntityData, Team};

/// Movement state for units
#[derive(Debug, Clone)]
pub struct MovementState {
    pub velocity: Vec3,
    pub speed: f32,
    pub is_moving: bool,
}

impl MovementState {
    pub fn new(speed: f32) -> Self {
        Self {
            velocity: Vec3::ZERO,
            speed,
            is_moving: false,
        }
    }
    
    pub fn set_direction(&mut self, direction: Vec3) {
        if direction.length_squared() > 0.001 {
            self.velocity = direction.normalize() * self.speed;
            self.is_moving = true;
        } else {
            self.velocity = Vec3::ZERO;
            self.is_moving = false;
        }
    }
}

/// Capture capability for units
#[derive(Debug, Clone, Copy)]
pub struct CaptureAbility {
    pub can_capture: bool,
    pub capture_rate: f32,  // Multiplier (player = 1.0, minion = 0.25)
}

impl CaptureAbility {
    pub fn player() -> Self {
        Self {
            can_capture: true,
            capture_rate: 1.0,
        }
    }
    
    pub fn minion() -> Self {
        Self {
            can_capture: true,
            capture_rate: 0.25,
        }
    }
    
    pub fn none() -> Self {
        Self {
            can_capture: false,
            capture_rate: 0.0,
        }
    }
}

/// Unit data shared by players and minions
#[derive(Debug, Clone)]
pub struct UnitData {
    pub entity: EntityData,
    pub movement: MovementState,
    pub capture: CaptureAbility,
}

impl UnitData {
    pub fn new_player(entity: EntityData, speed: f32) -> Self {
        Self {
            entity,
            movement: MovementState::new(speed),
            capture: CaptureAbility::player(),
        }
    }
    
    pub fn new_minion(entity: EntityData, speed: f32) -> Self {
        Self {
            entity,
            movement: MovementState::new(speed),
            capture: CaptureAbility::minion(),
        }
    }
    
    pub fn position(&self) -> Vec3 {
        self.entity.position
    }
    
    pub fn set_position(&mut self, pos: Vec3) {
        self.entity.position = pos;
    }
    
    pub fn team(&self) -> Team {
        self.entity.team
    }
    
    pub fn is_alive(&self) -> bool {
        self.entity.is_alive
    }
    
    pub fn take_damage(&mut self, amount: f32) {
        self.entity.take_damage(amount);
    }
    
    /// Update position based on velocity and delta time
    pub fn update_movement(&mut self, dt: f32) {
        if self.movement.is_moving {
            self.entity.position += self.movement.velocity * dt;
        }
    }
    
    /// Move toward a target position
    pub fn move_toward(&mut self, target: Vec3) {
        let direction = target - self.entity.position;
        self.movement.set_direction(direction);
    }
    
    /// Stop moving
    pub fn stop(&mut self) {
        self.movement.velocity = Vec3::ZERO;
        self.movement.is_moving = false;
    }
}
