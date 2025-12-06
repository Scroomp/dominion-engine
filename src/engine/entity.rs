//! Entity System - Core types for game entities
//!
//! Provides Entity trait, EntityId, and Team enum used by all
//! game objects (players, minions, projectiles, etc.)

use glam::Vec3;
use serde::{Serialize, Deserialize};

/// Unique identifier for entities
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EntityId(pub u64);

impl EntityId {
    pub fn new(id: u64) -> Self {
        Self(id)
    }
}

/// Team affiliation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Team {
    Ally,
    Enemy,
    Neutral,
}

impl Team {
    pub fn is_enemy_of(&self, other: Team) -> bool {
        match (self, other) {
            (Team::Ally, Team::Enemy) | (Team::Enemy, Team::Ally) => true,
            _ => false,
        }
    }
    
    pub fn color(&self) -> [f32; 3] {
        match self {
            Team::Ally => [0.2, 0.5, 0.9],   // Blue
            Team::Enemy => [0.9, 0.2, 0.2],  // Red
            Team::Neutral => [0.5, 0.5, 0.5], // Gray
        }
    }
}

/// Core entity data shared by all game objects
#[derive(Debug, Clone)]
pub struct EntityData {
    pub id: EntityId,
    pub position: Vec3,
    pub team: Team,
    pub health: f32,
    pub max_health: f32,
    pub is_alive: bool,
    pub radius: f32,  // Collision radius
}

impl EntityData {
    pub fn new(id: EntityId, position: Vec3, team: Team, max_health: f32, radius: f32) -> Self {
        Self {
            id,
            position,
            team,
            health: max_health,
            max_health,
            is_alive: true,
            radius,
        }
    }
    
    pub fn take_damage(&mut self, amount: f32) {
        self.health = (self.health - amount).max(0.0);
        if self.health <= 0.0 {
            self.is_alive = false;
        }
    }
    
    pub fn heal(&mut self, amount: f32) {
        self.health = (self.health + amount).min(self.max_health);
    }
}

/// Entity manager for generating IDs and tracking entities
pub struct EntityManager {
    next_id: u64,
}

impl EntityManager {
    pub fn new() -> Self {
        Self { next_id: 1 }
    }
    
    pub fn generate_id(&mut self) -> EntityId {
        let id = EntityId::new(self.next_id);
        self.next_id += 1;
        id
    }
}

impl Default for EntityManager {
    fn default() -> Self {
        Self::new()
    }
}
