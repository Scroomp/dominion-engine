//! Tether System - Links between entities
//!
//! Handles persistent links between entities that affect
//! movement speed and can damage/buff entities passing through.

use glam::Vec3;
use super::entity::{EntityId, Team};

/// A tether linking two entities
#[derive(Debug, Clone)]
pub struct Tether {
    pub id: EntityId,
    pub source_id: EntityId,
    pub target_id: EntityId,
    pub source_team: Team,
    pub source_pos: Vec3,
    pub target_pos: Vec3,
    pub is_ally_tether: bool,  // True = buff, False = debuff
    pub duration: f32,
    pub remaining: f32,
    pub width: f32,            // Collision width for pass-through
    pub speed_modifier: f32,   // Speed buff/slow percentage
    pub pass_through_damage: f32,
}

impl Tether {
    pub fn new(
        id: EntityId,
        source_id: EntityId,
        target_id: EntityId,
        source_team: Team,
        source_pos: Vec3,
        target_pos: Vec3,
        is_ally: bool,
    ) -> Self {
        Self {
            id,
            source_id,
            target_id,
            source_team,
            source_pos,
            target_pos,
            is_ally_tether: is_ally,
            duration: 4.0,
            remaining: 4.0,
            width: 3.0,
            speed_modifier: 0.30,    // 30% speed change
            pass_through_damage: 15.0,
        }
    }
    
    /// Update tether, returns false if expired
    pub fn update(&mut self, dt: f32, source_pos: Vec3, target_pos: Vec3) -> bool {
        self.source_pos = source_pos;
        self.target_pos = target_pos;
        self.remaining -= dt;
        self.remaining > 0.0
    }
    
    /// Get tether color based on type
    pub fn color(&self) -> [f32; 3] {
        if self.is_ally_tether {
            [0.3, 0.9, 0.3]  // Green for ally buff
        } else {
            [0.6, 0.3, 0.6]  // Purple for enemy debuff
        }
    }
    
    /// Check if a point is close to the tether line
    pub fn point_near_line(&self, point: Vec3, radius: f32) -> bool {
        let line_start = self.source_pos;
        let line_end = self.target_pos;
        let line_vec = line_end - line_start;
        let line_len = line_vec.length();
        
        if line_len < 0.01 {
            return false;
        }
        
        let line_dir = line_vec / line_len;
        let to_point = point - line_start;
        let proj_len = to_point.dot(line_dir).clamp(0.0, line_len);
        let closest = line_start + line_dir * proj_len;
        let dist = (point - closest).length();
        
        dist < (self.width + radius)
    }
    
    /// Get the speed modifier (positive for ally, negative for enemy)
    pub fn get_speed_effect(&self) -> f32 {
        if self.is_ally_tether {
            self.speed_modifier  // Positive = boost
        } else {
            -self.speed_modifier  // Negative = slow
        }
    }
}

/// Manages active tethers
#[derive(Debug, Default)]
pub struct TetherManager {
    tethers: Vec<Tether>,
    pass_through_hits: std::collections::HashSet<(EntityId, EntityId)>,  // (tether_id, entity_id)
}

impl TetherManager {
    pub fn new() -> Self {
        Self {
            tethers: Vec::new(),
            pass_through_hits: std::collections::HashSet::new(),
        }
    }
    
    /// Create a new tether
    pub fn create(&mut self, tether: Tether) {
        // Remove existing tether from same source
        self.tethers.retain(|t| t.source_id != tether.source_id);
        self.tethers.push(tether);
    }
    
    /// Update all tethers with new positions
    pub fn update_positions<F>(&mut self, dt: f32, mut get_pos: F)
    where
        F: FnMut(EntityId) -> Option<Vec3>,
    {
        self.tethers.retain_mut(|t| {
            if let (Some(src), Some(tgt)) = (get_pos(t.source_id), get_pos(t.target_id)) {
                t.update(dt, src, tgt)
            } else {
                false  // Remove if either entity missing
            }
        });
        
        // Clean up old pass-through hits for expired tethers
        let active_ids: std::collections::HashSet<_> = self.tethers.iter().map(|t| t.id).collect();
        self.pass_through_hits.retain(|(tid, _)| active_ids.contains(tid));
    }
    
    /// Check for pass-through collisions, returns (tether, crossed_entity_id, is_enemy)
    pub fn check_pass_through(
        &mut self,
        entity_id: EntityId,
        entity_team: Team,
        entity_pos: Vec3,
        entity_radius: f32,
    ) -> Vec<(&Tether, bool)> {
        let mut results = Vec::new();
        
        for tether in &self.tethers {
            // Skip source and target entities
            if entity_id == tether.source_id || entity_id == tether.target_id {
                continue;
            }
            
            // Check if already hit by this tether
            let key = (tether.id, entity_id);
            if self.pass_through_hits.contains(&key) {
                continue;
            }
            
            // Check collision
            if tether.point_near_line(entity_pos, entity_radius) {
                self.pass_through_hits.insert(key);
                let is_enemy = tether.source_team.is_enemy_of(entity_team);
                results.push((tether, is_enemy));
            }
        }
        
        results
    }
    
    /// Get all active tethers
    pub fn iter(&self) -> impl Iterator<Item = &Tether> {
        self.tethers.iter()
    }
    
    /// Get tethers affecting a specific entity (as source or target)
    pub fn affecting(&self, entity_id: EntityId) -> impl Iterator<Item = &Tether> {
        self.tethers.iter().filter(move |t| t.source_id == entity_id || t.target_id == entity_id)
    }
    
    /// Check if entity has active tether as source
    pub fn has_active_tether(&self, source_id: EntityId) -> bool {
        self.tethers.iter().any(|t| t.source_id == source_id)
    }
    
    /// Remove tether from source
    pub fn remove_by_source(&mut self, source_id: EntityId) {
        self.tethers.retain(|t| t.source_id != source_id);
    }
}
