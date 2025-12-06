//! Buff/Debuff System - Status effects on entities
//!
//! Tracks temporary buffs and debuffs like speed changes,
//! shields, and ability empowerment.

use glam::Vec3;
use super::entity::EntityId;

/// Types of buffs/debuffs
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BuffType {
    /// Speed increase (percentage, e.g., 0.3 = 30% faster)
    SpeedBoost(f32),
    /// Speed decrease (percentage, e.g., 0.3 = 30% slower)
    SpeedSlow(f32),
    /// Damage absorption shield (flat HP amount)
    Shield(f32),
    /// Next ability is empowered (Mystic R)
    Empowered,
}

impl BuffType {
    /// Get display color for this buff type
    pub fn color(&self) -> [f32; 3] {
        match self {
            BuffType::SpeedBoost(_) => [0.3, 0.9, 0.3],  // Green
            BuffType::SpeedSlow(_) => [0.6, 0.3, 0.6],   // Purple
            BuffType::Shield(_) => [0.9, 0.9, 0.3],      // Yellow
            BuffType::Empowered => [1.0, 0.6, 0.0],      // Orange
        }
    }
    
    /// Check if this is a positive buff
    pub fn is_positive(&self) -> bool {
        matches!(self, BuffType::SpeedBoost(_) | BuffType::Shield(_) | BuffType::Empowered)
    }
}

/// A buff/debuff instance on an entity
#[derive(Debug, Clone)]
pub struct Buff {
    pub buff_type: BuffType,
    pub duration: f32,
    pub remaining: f32,
    pub source_id: EntityId,
}

impl Buff {
    pub fn new(buff_type: BuffType, duration: f32, source_id: EntityId) -> Self {
        Self {
            buff_type,
            duration,
            remaining: duration,
            source_id,
        }
    }
    
    /// Update buff, returns false if expired
    pub fn update(&mut self, dt: f32) -> bool {
        self.remaining -= dt;
        self.remaining > 0.0
    }
    
    /// Get remaining duration as ratio (0.0 to 1.0)
    pub fn remaining_ratio(&self) -> f32 {
        (self.remaining / self.duration).clamp(0.0, 1.0)
    }
}

/// Manages buffs for a single entity
#[derive(Debug, Default)]
pub struct EntityBuffs {
    pub buffs: Vec<Buff>,
}

impl EntityBuffs {
    pub fn new() -> Self {
        Self { buffs: Vec::new() }
    }
    
    /// Add a buff (replaces existing of same type from same source)
    pub fn add(&mut self, buff: Buff) {
        // Remove existing buff of same type from same source
        self.buffs.retain(|b| {
            !(std::mem::discriminant(&b.buff_type) == std::mem::discriminant(&buff.buff_type)
                && b.source_id == buff.source_id)
        });
        self.buffs.push(buff);
    }
    
    /// Update all buffs, removing expired ones
    pub fn update(&mut self, dt: f32) {
        self.buffs.retain_mut(|b| b.update(dt));
    }
    
    /// Get total speed modifier (multiplicative)
    pub fn speed_modifier(&self) -> f32 {
        let mut modifier = 1.0;
        for buff in &self.buffs {
            match buff.buff_type {
                BuffType::SpeedBoost(pct) => modifier *= 1.0 + pct,
                BuffType::SpeedSlow(pct) => modifier *= 1.0 - pct,
                _ => {}
            }
        }
        modifier.max(0.1)  // Minimum 10% speed
    }
    
    /// Get total shield amount
    pub fn shield_amount(&self) -> f32 {
        self.buffs.iter()
            .filter_map(|b| match b.buff_type {
                BuffType::Shield(amount) => Some(amount),
                _ => None,
            })
            .sum()
    }
    
    /// Check if empowered (and consume it)
    pub fn consume_empowered(&mut self) -> bool {
        let idx = self.buffs.iter().position(|b| matches!(b.buff_type, BuffType::Empowered));
        if let Some(i) = idx {
            self.buffs.remove(i);
            true
        } else {
            false
        }
    }
    
    /// Check if empowered (without consuming)
    pub fn is_empowered(&self) -> bool {
        self.buffs.iter().any(|b| matches!(b.buff_type, BuffType::Empowered))
    }
    
    /// Apply shield damage, returns remaining damage after shield
    pub fn apply_shield_damage(&mut self, damage: f32) -> f32 {
        let mut remaining = damage;
        
        // Drain shields in order
        self.buffs.retain_mut(|b| {
            if let BuffType::Shield(ref mut amount) = b.buff_type {
                if remaining > 0.0 {
                    if *amount > remaining {
                        *amount -= remaining;
                        remaining = 0.0;
                        return true;  // Shield still has HP
                    } else {
                        remaining -= *amount;
                        return false;  // Shield depleted
                    }
                }
            }
            true
        });
        
        remaining
    }
    
    /// Check if has any buffs
    pub fn is_empty(&self) -> bool {
        self.buffs.is_empty()
    }
}

/// Global buff manager tracking buffs per entity
#[derive(Debug, Default)]
pub struct BuffManager {
    entity_buffs: std::collections::HashMap<EntityId, EntityBuffs>,
}

impl BuffManager {
    pub fn new() -> Self {
        Self {
            entity_buffs: std::collections::HashMap::new(),
        }
    }
    
    /// Apply a buff to an entity
    pub fn apply(&mut self, target_id: EntityId, buff: Buff) {
        self.entity_buffs
            .entry(target_id)
            .or_default()
            .add(buff);
    }
    
    /// Get buffs for an entity
    pub fn get(&self, entity_id: EntityId) -> Option<&EntityBuffs> {
        self.entity_buffs.get(&entity_id)
    }
    
    /// Get mutable buffs for an entity
    pub fn get_mut(&mut self, entity_id: EntityId) -> Option<&mut EntityBuffs> {
        self.entity_buffs.get_mut(&entity_id)
    }
    
    /// Update all buffs
    pub fn update(&mut self, dt: f32) {
        for buffs in self.entity_buffs.values_mut() {
            buffs.update(dt);
        }
        // Remove entities with no buffs
        self.entity_buffs.retain(|_, b| !b.is_empty());
    }
    
    /// Speed modifier for entity (1.0 if no buffs)
    pub fn speed_modifier(&self, entity_id: EntityId) -> f32 {
        self.entity_buffs
            .get(&entity_id)
            .map(|b| b.speed_modifier())
            .unwrap_or(1.0)
    }
}
