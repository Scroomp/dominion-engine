//! Character System - Playable character definitions
//!
//! Defines different playable characters with unique abilities,
//! stats, and visual appearance.

use serde::{Serialize, Deserialize};
use super::ability::AbilityLoadout;

/// Character type/class
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CharacterType {
    /// First character: Ezreal-style ADC
    /// Q: Fast narrow skillshot, E: Blink, R: Wide slow pierce
    Striker,
    
    /// Second character: Tanky bruiser
    /// Q: Short range cone, E: Dash + shield, R: Ground slam AOE
    Titan,
    
    /// Third character: Support/healer
    /// Q: Cone damage/heal, W: Tether, E: Shield, R: Empower (charged)
    Mystic,
}

impl CharacterType {
    /// Get display name
    pub fn name(&self) -> &'static str {
        match self {
            CharacterType::Striker => "Striker",
            CharacterType::Titan => "Titan",
            CharacterType::Mystic => "Mystic",
        }
    }
    
    /// Get character color (for player mesh)
    pub fn color(&self) -> [f32; 3] {
        match self {
            CharacterType::Striker => [0.2, 0.5, 0.9],  // Blue
            CharacterType::Titan => [0.7, 0.3, 0.2],    // Red-brown
            CharacterType::Mystic => [0.3, 0.8, 0.7],   // Teal/Cyan
        }
    }
    
    /// Get character base stats
    pub fn stats(&self) -> CharacterStats {
        match self {
            CharacterType::Striker => CharacterStats {
                max_health: 100.0,
                move_speed: 40.0,
                attack_damage: 10.0,
                size: 3.0,
            },
            CharacterType::Titan => CharacterStats {
                max_health: 150.0,
                move_speed: 32.0,
                attack_damage: 15.0,
                size: 4.0,
            },
            CharacterType::Mystic => CharacterStats {
                max_health: 90.0,      // Squishy support
                move_speed: 38.0,      // Medium speed
                attack_damage: 8.0,    // Low base damage
                size: 2.5,             // Smaller
            },
        }
    }
    
    /// Get ability loadout for this character
    pub fn abilities(&self) -> AbilityLoadout {
        match self {
            CharacterType::Striker => AbilityLoadout::striker(),
            CharacterType::Titan => AbilityLoadout::titan(),
            CharacterType::Mystic => AbilityLoadout::mystic(),
        }
    }
    
    /// Check if this character uses the Mystic ability system (charged R, etc)
    pub fn is_mystic(&self) -> bool {
        matches!(self, CharacterType::Mystic)
    }
}

/// Character base stats
#[derive(Debug, Clone, Copy)]
pub struct CharacterStats {
    pub max_health: f32,
    pub move_speed: f32,
    pub attack_damage: f32,
    pub size: f32,
}

impl Default for CharacterType {
    fn default() -> Self {
        CharacterType::Striker
    }
}

