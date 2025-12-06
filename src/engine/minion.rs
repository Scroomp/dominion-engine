//! Minion System - AI-controlled lane minions
//!
//! Minions spawn from team bases, follow lanes toward capture points,
//! and can capture points at reduced speed. They take damage from
//! enemy-controlled capture points.

use glam::Vec3;
use super::entity::{EntityId, EntityData, Team, EntityManager};
use super::unit::UnitData;

/// Minion type variants
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinionType {
    Melee,
    Ranged,
    Siege,
}

impl MinionType {
    pub fn health(&self) -> f32 {
        25.0  // All minions have 25 HP now
    }
    
    pub fn speed(&self) -> f32 {
        match self {
            MinionType::Melee => 25.0,
            MinionType::Ranged => 22.0,
            MinionType::Siege => 18.0,
        }
    }
    
    pub fn radius(&self) -> f32 {
        match self {
            MinionType::Melee => 3.0,
            MinionType::Ranged => 2.5,
            MinionType::Siege => 4.0,
        }
    }
    
    pub fn attack_damage(&self) -> f32 {
        match self {
            MinionType::Melee => 5.0,
            MinionType::Ranged => 4.0,
            MinionType::Siege => 8.0,
        }
    }
    
    pub fn attack_range(&self) -> f32 {
        match self {
            MinionType::Melee => 8.0,
            MinionType::Ranged => 20.0,
            MinionType::Siege => 15.0,
        }
    }
}

/// Minion AI state
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MinionState {
    Moving,     // Following waypoints
    Capturing,  // On a capture point
    Fighting,   // In combat with enemy
}

/// A minion in the game
#[derive(Debug, Clone)]
pub struct Minion {
    pub unit: UnitData,
    pub minion_type: MinionType,
    pub current_waypoint: usize,
    pub waypoints: Vec<Vec3>,
    pub state: MinionState,
    pub attack_cooldown: f32,
    pub target_id: Option<EntityId>,
}

impl Minion {
    pub fn new(
        entity_mgr: &mut EntityManager,
        spawn_pos: Vec3,
        team: Team,
        minion_type: MinionType,
        waypoints: Vec<Vec3>,
    ) -> Self {
        let entity = EntityData::new(
            entity_mgr.generate_id(),
            spawn_pos,
            team,
            minion_type.health(),
            minion_type.radius(),
        );
        
        Self {
            unit: UnitData::new_minion(entity, minion_type.speed()),
            minion_type,
            current_waypoint: 0,
            waypoints,
            state: MinionState::Moving,
            attack_cooldown: 0.0,
            target_id: None,
        }
    }
    
    /// Update minion AI - basic movement (capture logic handled by game loop)
    pub fn update(&mut self, dt: f32) {
        if !self.unit.is_alive() {
            return;
        }
        
        // Tick attack cooldown
        if self.attack_cooldown > 0.0 {
            self.attack_cooldown -= dt;
        }
        
        // Only move if in Moving state
        if self.state == MinionState::Moving {
            if self.current_waypoint < self.waypoints.len() {
                let target = self.waypoints[self.current_waypoint];
                let to_target = target - self.unit.position();
                let dist = to_target.length();
                
                // Move toward waypoint (don't auto-advance, let capture logic handle it)
                if dist > 5.0 {
                    self.unit.move_toward(target);
                } else {
                    // At waypoint, stop and wait for capture logic
                    self.unit.stop();
                }
            } else {
                self.unit.stop();
            }
        } else {
            self.unit.stop();
        }
        
        self.unit.update_movement(dt);
    }
    
    /// Can this minion attack right now?
    pub fn can_attack(&self) -> bool {
        self.attack_cooldown <= 0.0 && self.unit.is_alive()
    }
    
    /// Perform an attack, return damage dealt
    pub fn attack(&mut self) -> f32 {
        if self.can_attack() {
            self.attack_cooldown = 1.0;  // 1 second between attacks
            self.minion_type.attack_damage()
        } else {
            0.0
        }
    }
    
    pub fn id(&self) -> EntityId {
        self.unit.entity.id
    }
    
    pub fn position(&self) -> Vec3 {
        self.unit.position()
    }
    
    pub fn team(&self) -> Team {
        self.unit.team()
    }
    
    pub fn is_alive(&self) -> bool {
        self.unit.is_alive()
    }
    
    pub fn health(&self) -> f32 {
        self.unit.entity.health
    }
    
    pub fn max_health(&self) -> f32 {
        self.unit.entity.max_health
    }
    
    pub fn take_damage(&mut self, amount: f32) {
        self.unit.take_damage(amount);
    }
}

/// Manager for all minions
#[derive(Debug, Default)]
pub struct MinionManager {
    pub minions: Vec<Minion>,
}

impl MinionManager {
    pub fn new() -> Self {
        Self {
            minions: Vec::new(),
        }
    }
    
    pub fn spawn(&mut self, minion: Minion) {
        self.minions.push(minion);
    }
    
    /// Update all minions (movement only)
    pub fn update(&mut self, dt: f32) {
        for minion in &mut self.minions {
            minion.update(dt);
        }
        
        // Remove dead minions
        self.minions.retain(|m| m.is_alive());
    }
    
    /// Process combat between minions
    pub fn update_combat(&mut self) {
        let n = self.minions.len();
        
        // Collect attack actions: (attacker_idx, damage, target_idx)
        let mut attacks: Vec<(usize, f32, usize)> = Vec::new();
        
        for i in 0..n {
            if !self.minions[i].is_alive() || !self.minions[i].can_attack() {
                continue;
            }
            
            let attacker_pos = self.minions[i].position();
            let attacker_team = self.minions[i].team();
            let attack_range = self.minions[i].minion_type.attack_range();
            
            // Find closest enemy in range
            let mut closest_enemy: Option<(usize, f32)> = None;
            for j in 0..n {
                if i == j || !self.minions[j].is_alive() {
                    continue;
                }
                if !attacker_team.is_enemy_of(self.minions[j].team()) {
                    continue;
                }
                
                let dist = (self.minions[j].position() - attacker_pos).length();
                if dist <= attack_range {
                    match closest_enemy {
                        None => closest_enemy = Some((j, dist)),
                        Some((_, prev_dist)) if dist < prev_dist => {
                            closest_enemy = Some((j, dist));
                        }
                        _ => {}
                    }
                }
            }
            
            // If enemy in range, attack
            if let Some((target_idx, _)) = closest_enemy {
                attacks.push((i, self.minions[i].minion_type.attack_damage(), target_idx));
            }
        }
        
        // Apply attacks
        for (attacker_idx, damage, target_idx) in attacks {
            self.minions[attacker_idx].attack_cooldown = 1.0;
            self.minions[attacker_idx].state = MinionState::Fighting;
            self.minions[target_idx].take_damage(damage);
        }
        
        // Reset Fighting state only if no enemies nearby
        let n = self.minions.len();
        for i in 0..n {
            if self.minions[i].state != MinionState::Fighting || !self.minions[i].is_alive() {
                continue;
            }
            
            let pos = self.minions[i].position();
            let team = self.minions[i].team();
            let range = self.minions[i].minion_type.attack_range() * 1.5;  // Slightly larger detection
            
            // Check if any enemy is still nearby
            let has_enemy_nearby = (0..n).any(|j| {
                if i == j || !self.minions[j].is_alive() {
                    return false;
                }
                if !team.is_enemy_of(self.minions[j].team()) {
                    return false;
                }
                (self.minions[j].position() - pos).length() <= range
            });
            
            if !has_enemy_nearby {
                self.minions[i].state = MinionState::Moving;
            }
        }
    }
    
    pub fn iter(&self) -> impl Iterator<Item = &Minion> {
        self.minions.iter()
    }
    
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Minion> {
        self.minions.iter_mut()
    }
    
    pub fn get_mut(&mut self, index: usize) -> Option<&mut Minion> {
        self.minions.get_mut(index)
    }
    
    pub fn count(&self) -> usize {
        self.minions.len()
    }
}
