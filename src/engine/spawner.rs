//! Spawner System - Wave spawning for minions
//!
//! Handles periodic spawning of minion waves from team bases.

use glam::Vec3;
use std::time::{Duration, Instant};
use super::entity::{Team, EntityManager};
use super::minion::{Minion, MinionType, MinionManager};

/// Configuration for minion wave spawning
#[derive(Debug, Clone)]
pub struct SpawnConfig {
    pub wave_interval: Duration,    // Time between wave groups
    pub minion_interval: Duration,  // Time between minions within wave
    pub minions_per_wave: usize,    // Max minions in current wave (cycles 1, 2, 3)
}

impl Default for SpawnConfig {
    fn default() -> Self {
        Self {
            wave_interval: Duration::from_secs(30),   // 30s between wave groups
            minion_interval: Duration::from_millis(500),  // 0.5s between minions (tighter groups)
            minions_per_wave: 3,
        }
    }
}

/// Lane spawner - spawns minions for one team on one lane
#[derive(Debug)]
pub struct LaneSpawner {
    pub team: Team,
    pub spawn_position: Vec3,
    pub waypoints: Vec<Vec3>,
    pub last_spawn_time: Instant,
    pub last_wave_time: Instant,
    pub config: SpawnConfig,
    pub spawn_count: usize,       // Total spawns (for type cycling)
    pub wave_spawn_count: usize,  // Spawns in current wave
    pub current_wave_size: usize, // Size of current wave (1, 2, or 3)
    pub enabled: bool,
}

impl LaneSpawner {
    pub fn new(team: Team, spawn_pos: Vec3, waypoints: Vec<Vec3>) -> Self {
        Self {
            team,
            spawn_position: spawn_pos,
            waypoints,
            last_spawn_time: Instant::now(),
            last_wave_time: Instant::now(),
            config: SpawnConfig::default(),
            spawn_count: 0,
            wave_spawn_count: 0,
            current_wave_size: 1,  // Start with wave of 1
            enabled: true,
        }
    }
    
    /// Check if it's time to spawn a new minion
    pub fn should_spawn(&self) -> bool {
        if !self.enabled {
            return false;
        }
        
        // If wave is complete, wait for wave interval
        if self.wave_spawn_count >= self.current_wave_size {
            return self.last_wave_time.elapsed() >= self.config.wave_interval;
        }
        
        // Otherwise, check minion interval within wave
        self.last_spawn_time.elapsed() >= self.config.minion_interval
    }
    
    /// Spawn a single minion (cycles: melee, melee, ranged)
    pub fn spawn_minion(
        &mut self,
        entity_mgr: &mut EntityManager,
        minion_mgr: &mut MinionManager,
    ) {
        // Start new wave if previous complete
        if self.wave_spawn_count >= self.current_wave_size {
            self.wave_spawn_count = 0;
            // Cycle wave size: 1 -> 2 -> 3 -> 1...
            self.current_wave_size = (self.current_wave_size % 3) + 1;
            self.last_wave_time = Instant::now();
        }
        
        // Cycle through: melee, melee, ranged
        let minion_type = match self.spawn_count % 3 {
            0 | 1 => MinionType::Melee,
            _ => MinionType::Ranged,
        };
        
        // Small random offset to prevent stacking
        let offset = Vec3::new(
            ((self.spawn_count % 5) as f32 - 2.0) * 3.0,
            0.0,
            ((self.spawn_count / 5 % 3) as f32 - 1.0) * 3.0,
        );
        let spawn_pos = self.spawn_position + offset;
        
        let minion = Minion::new(
            entity_mgr,
            spawn_pos,
            self.team,
            minion_type,
            self.waypoints.clone(),
        );
        
        minion_mgr.spawn(minion);
        self.spawn_count += 1;
        self.wave_spawn_count += 1;
        self.last_spawn_time = Instant::now();
    }
}

/// Spawner manager - handles all lane spawners
#[derive(Debug, Default)]
pub struct SpawnerManager {
    pub spawners: Vec<LaneSpawner>,
}

impl SpawnerManager {
    pub fn new() -> Self {
        Self {
            spawners: Vec::new(),
        }
    }
    
    pub fn add_spawner(&mut self, spawner: LaneSpawner) {
        self.spawners.push(spawner);
    }
    
    /// Update all spawners, spawning minions as needed
    pub fn update(
        &mut self,
        entity_mgr: &mut EntityManager,
        minion_mgr: &mut MinionManager,
    ) {
        for spawner in &mut self.spawners {
            if spawner.should_spawn() {
                spawner.spawn_minion(entity_mgr, minion_mgr);
            }
        }
    }
    
    /// Create standard Dominion-style spawners
    /// Pentagon layout: 0=North, 1=NE, 2=SE, 3=SW, 4=NW
    pub fn setup_dominion(
        &mut self,
        capture_positions: &[(f32, f32)],
    ) {
        // Spawn positions aligned with NW/NE horizontally (at y=-86, same as those points)
        let left_base = Vec3::new(-340.0, 2.0, -86.0);   // West, aligned with NW
        let right_base = Vec3::new(340.0, 2.0, -86.0);   // East, aligned with NE
        
        // Capture points as Vec3
        let north = Vec3::new(capture_positions[0].0, 2.0, capture_positions[0].1);
        let ne = Vec3::new(capture_positions[1].0, 2.0, capture_positions[1].1);
        let se = Vec3::new(capture_positions[2].0, 2.0, capture_positions[2].1);
        let sw = Vec3::new(capture_positions[3].0, 2.0, capture_positions[3].1);
        let nw = Vec3::new(capture_positions[4].0, 2.0, capture_positions[4].1);
        
        // Ally spawner: Left -> NW -> North -> NE (top lane)
        self.add_spawner(LaneSpawner::new(
            Team::Ally,
            left_base,
            vec![nw, north, ne],  // Path across top
        ));
        
        // Ally spawner: Left -> NW -> SW -> SE (bottom lane)
        self.add_spawner(LaneSpawner::new(
            Team::Ally,
            left_base,
            vec![nw, sw, se],  // Path across bottom
        ));
        
        // Enemy spawner: Right -> NE -> North -> NW (top lane)
        self.add_spawner(LaneSpawner::new(
            Team::Enemy,
            right_base,
            vec![ne, north, nw],  // Path across top
        ));
        
        // Enemy spawner: Right -> NE -> SE -> SW (bottom lane)
        self.add_spawner(LaneSpawner::new(
            Team::Enemy,
            right_base,
            vec![ne, se, sw],  // Path across bottom
        ));
    }
}
