//! Ability System - Shared ability infrastructure
//!
//! Provides the Ability trait and cooldown management used by
//! all character abilities (skillshots, blinks, etc.)

use std::time::{Duration, Instant};

/// Ability slot keybindings
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AbilitySlot {
    Q,
    W,
    E,
    R,
}

/// Cooldown tracking
#[derive(Debug, Clone)]
pub struct Cooldown {
    duration: Duration,
    last_used: Option<Instant>,
}

impl Cooldown {
    pub fn new(seconds: f32) -> Self {
        Self {
            duration: Duration::from_secs_f32(seconds),
            last_used: None,
        }
    }
    
    pub fn is_ready(&self) -> bool {
        match self.last_used {
            None => true,
            Some(last) => last.elapsed() >= self.duration,
        }
    }
    
    pub fn remaining(&self) -> f32 {
        match self.last_used {
            None => 0.0,
            Some(last) => {
                let elapsed = last.elapsed();
                if elapsed >= self.duration {
                    0.0
                } else {
                    (self.duration - elapsed).as_secs_f32()
                }
            }
        }
    }
    
    /// Returns ratio of cooldown remaining (1.0 = just triggered, 0.0 = ready)
    pub fn remaining_ratio(&self) -> f32 {
        match self.last_used {
            None => 0.0,
            Some(last) => {
                let elapsed = last.elapsed();
                if elapsed >= self.duration {
                    0.0
                } else {
                    1.0 - (elapsed.as_secs_f32() / self.duration.as_secs_f32())
                }
            }
        }
    }
    
    pub fn trigger(&mut self) {
        self.last_used = Some(Instant::now());
    }
    
    pub fn reset(&mut self) {
        self.last_used = None;
    }
}

/// Charged cooldown for abilities with multiple uses (e.g., Mystic R)
#[derive(Debug, Clone)]
pub struct ChargedCooldown {
    max_charges: u8,
    current_charges: u8,
    charge_duration: Duration,  // Time to regenerate one charge
    charge_timer: Option<Instant>,  // When last charge started regenerating
    use_duration: Duration,  // Minimum time between uses
    last_used: Option<Instant>,
}

impl ChargedCooldown {
    pub fn new(max_charges: u8, charge_seconds: f32, use_seconds: f32) -> Self {
        Self {
            max_charges,
            current_charges: max_charges,
            charge_duration: Duration::from_secs_f32(charge_seconds),
            charge_timer: None,
            use_duration: Duration::from_secs_f32(use_seconds),
            last_used: None,
        }
    }
    
    /// Update charge regeneration
    pub fn update(&mut self) {
        // Check if we need to regenerate a charge
        if self.current_charges < self.max_charges {
            if let Some(timer) = self.charge_timer {
                if timer.elapsed() >= self.charge_duration {
                    self.current_charges += 1;
                    if self.current_charges < self.max_charges {
                        self.charge_timer = Some(Instant::now());
                    } else {
                        self.charge_timer = None;
                    }
                }
            } else {
                // Start charging
                self.charge_timer = Some(Instant::now());
            }
        }
    }
    
    /// Check if ability can be used
    pub fn can_use(&self) -> bool {
        if self.current_charges == 0 {
            return false;
        }
        match self.last_used {
            None => true,
            Some(last) => last.elapsed() >= self.use_duration,
        }
    }
    
    /// Use one charge
    pub fn use_charge(&mut self) {
        if self.current_charges > 0 {
            let was_full = self.current_charges == self.max_charges;
            self.current_charges -= 1;
            self.last_used = Some(Instant::now());
            
            // Start charge timer if we just went from full
            if was_full && self.charge_timer.is_none() {
                self.charge_timer = Some(Instant::now());
            }
        }
    }
    
    /// Get current charge count
    pub fn charges(&self) -> u8 {
        self.current_charges
    }
    
    /// Get max charges
    pub fn max_charges(&self) -> u8 {
        self.max_charges
    }
    
    /// Get charge regeneration progress (0.0 to 1.0)
    pub fn charge_progress(&self) -> f32 {
        if self.current_charges >= self.max_charges {
            return 1.0;
        }
        match self.charge_timer {
            None => 0.0,
            Some(timer) => {
                let elapsed = timer.elapsed().as_secs_f32();
                let total = self.charge_duration.as_secs_f32();
                (elapsed / total).min(1.0)
            }
        }
    }
    
    /// Get use cooldown remaining ratio (for UI)
    pub fn use_cooldown_ratio(&self) -> f32 {
        if self.current_charges == 0 {
            return self.charge_progress().max(0.01);  // Show charge progress instead
        }
        match self.last_used {
            None => 0.0,
            Some(last) => {
                let elapsed = last.elapsed();
                if elapsed >= self.use_duration {
                    0.0
                } else {
                    1.0 - (elapsed.as_secs_f32() / self.use_duration.as_secs_f32())
                }
            }
        }
    }
}

/// Configuration for a skillshot ability
#[derive(Debug, Clone)]
pub struct SkillshotConfig {
    pub range: f32,
    pub width: f32,
    pub speed: f32,
    pub damage: f32,
    pub cooldown_secs: f32,
    pub piercing: bool,  // If false, stops on first hit
}

impl SkillshotConfig {
    /// Ezreal Q style - fast, narrow, stops on first hit
    pub fn ezreal_q() -> Self {
        Self {
            range: 200.0,
            width: 4.0,
            speed: 400.0,
            damage: 25.0,
            cooldown_secs: 1.5,
            piercing: false,
        }
    }
    
    /// Ultimate R - wide, slow, piercing skillshot with high damage
    pub fn ultimate_r() -> Self {
        Self {
            range: 300.0,    // Longer range
            width: 12.0,     // 3x wider than Q
            speed: 150.0,    // Much slower than Q
            damage: 80.0,    // High damage
            cooldown_secs: 15.0,  // Long cooldown
            piercing: true,  // Goes through enemies
        }
    }
    
    /// Titan Q - wide, slow, melee-range cone attack
    pub fn titan_q() -> Self {
        Self {
            range: 60.0,     // Short range
            width: 20.0,     // Very wide
            speed: 200.0,    // Medium speed
            damage: 40.0,    // Higher damage than Striker Q
            cooldown_secs: 2.5,
            piercing: true,  // Hits all enemies in cone
        }
    }
    
    /// Titan R - massive ground slam, huge slow projectile
    pub fn titan_r() -> Self {
        Self {
            range: 150.0,    // Medium range
            width: 30.0,     // Massive width
            speed: 80.0,     // Very slow
            damage: 120.0,   // Huge damage
            cooldown_secs: 20.0,
            piercing: true,
        }
    }
}

/// Configuration for a blink ability
#[derive(Debug, Clone)]
pub struct BlinkConfig {
    pub range: f32,
    pub cooldown_secs: f32,
}

impl BlinkConfig {
    /// Standard blink - capture point diameter range
    pub fn standard(capture_diameter: f32) -> Self {
        Self {
            range: capture_diameter,
            cooldown_secs: 5.0,
        }
    }
    
    /// Short dash - Titan's dash ability
    pub fn short_dash() -> Self {
        Self {
            range: 25.0,  // Short dash distance
            cooldown_secs: 8.0,
        }
    }
}

/// Player's ability loadout
#[derive(Debug)]
pub struct AbilityLoadout {
    pub skillshot: Option<SkillshotConfig>,
    pub skillshot_cooldown: Cooldown,
    pub blink: Option<BlinkConfig>,
    pub blink_cooldown: Cooldown,
    pub ultimate: Option<SkillshotConfig>,
    pub ultimate_cooldown: Cooldown,
}

impl AbilityLoadout {
    pub fn new() -> Self {
        Self::striker()  // Default to Striker
    }
    
    /// Striker loadout: fast Q, blink E, wide slow R
    pub fn striker() -> Self {
        Self {
            skillshot: Some(SkillshotConfig::ezreal_q()),
            skillshot_cooldown: Cooldown::new(1.5),
            blink: Some(BlinkConfig::standard(40.0)),
            blink_cooldown: Cooldown::new(5.0),
            ultimate: Some(SkillshotConfig::ultimate_r()),
            ultimate_cooldown: Cooldown::new(15.0),
        }
    }
    
    /// Titan loadout: wide slow Q, short dash E, massive ground slam R
    pub fn titan() -> Self {
        Self {
            skillshot: Some(SkillshotConfig::titan_q()),
            skillshot_cooldown: Cooldown::new(2.5),
            blink: Some(BlinkConfig::short_dash()),
            blink_cooldown: Cooldown::new(8.0),
            ultimate: Some(SkillshotConfig::titan_r()),
            ultimate_cooldown: Cooldown::new(20.0),
        }
    }
    
    /// Mystic loadout: Uses separate MysticAbilities system
    /// This returns a minimal loadout - actual abilities handled by MysticAbilities
    pub fn mystic() -> Self {
        Self {
            // Mystic Q is a cone, not projectile - handled separately
            skillshot: None,
            skillshot_cooldown: Cooldown::new(3.0),
            // Mystic has no blink - handled separately for tether/shield
            blink: None,
            blink_cooldown: Cooldown::new(6.0),
            // Mystic R is empowered charges - handled by ChargedCooldown
            ultimate: None,
            ultimate_cooldown: Cooldown::new(2.0),  // Short use cooldown, charges build slowly
        }
    }
    
    pub fn can_use_skillshot(&self) -> bool {
        self.skillshot.is_some() && self.skillshot_cooldown.is_ready()
    }
    
    pub fn can_use_blink(&self) -> bool {
        self.blink.is_some() && self.blink_cooldown.is_ready()
    }
    
    pub fn can_use_ultimate(&self) -> bool {
        self.ultimate.is_some() && self.ultimate_cooldown.is_ready()
    }
}

impl Default for AbilityLoadout {
    fn default() -> Self {
        Self::new()
    }
}

/// Mystic-specific ability configuration
#[derive(Debug, Clone)]
pub struct MysticConfig {
    // Q - Cone Blast
    pub cone_range: f32,
    pub cone_angle: f32,  // Half-angle in degrees
    pub cone_damage: f32,
    pub cone_heal_base: f32,
    pub cone_heal_missing_hp_bonus: f32,  // Extra heal per % missing HP
    
    // W - Tether
    pub tether_range: f32,
    pub tether_duration: f32,
    pub tether_speed_modifier: f32,  // 0.3 = 30%
    pub tether_pass_damage: f32,
    
    // E - Shield
    pub shield_range: f32,
    pub shield_amount: f32,
    pub shield_duration: f32,
    pub shield_aoe_radius: f32,  // For empowered
    pub shield_aoe_damage: f32,
}

impl Default for MysticConfig {
    fn default() -> Self {
        Self {
            cone_range: 50.0,
            cone_angle: 45.0,  // 90 degree total cone
            cone_damage: 35.0,
            cone_heal_base: 15.0,
            cone_heal_missing_hp_bonus: 0.3,  // +30% of missing HP as heal
            
            tether_range: 80.0,
            tether_duration: 4.0,
            tether_speed_modifier: 0.30,
            tether_pass_damage: 15.0,
            
            shield_range: 100.0,
            shield_amount: 50.0,
            shield_duration: 3.0,
            shield_aoe_radius: 30.0,
            shield_aoe_damage: 40.0,
        }
    }
}

/// Mystic-specific ability state
#[derive(Debug)]
pub struct MysticAbilities {
    pub config: MysticConfig,
    
    // Cooldowns
    pub q_cooldown: Cooldown,
    pub w_cooldown: Cooldown,
    pub e_cooldown: Cooldown,
    pub r_charges: ChargedCooldown,
    
    // State
    pub is_empowered: bool,  // Next ability is empowered
}

impl MysticAbilities {
    pub fn new() -> Self {
        Self {
            config: MysticConfig::default(),
            q_cooldown: Cooldown::new(3.0),
            w_cooldown: Cooldown::new(10.0),
            e_cooldown: Cooldown::new(8.0),
            r_charges: ChargedCooldown::new(2, 25.0, 1.5),  // 2 charges, 25s regen, 1.5s between uses
            is_empowered: false,
        }
    }
    
    /// Update charge regeneration
    pub fn update(&mut self) {
        self.r_charges.update();
    }
    
    pub fn can_use_q(&self) -> bool {
        self.q_cooldown.is_ready()
    }
    
    pub fn can_use_w(&self) -> bool {
        self.w_cooldown.is_ready()
    }
    
    pub fn can_use_e(&self) -> bool {
        self.e_cooldown.is_ready()
    }
    
    pub fn can_use_r(&self) -> bool {
        self.r_charges.can_use()
    }
    
    /// Use R to empower next ability
    pub fn use_empower(&mut self) -> bool {
        if self.r_charges.can_use() {
            self.r_charges.use_charge();
            self.is_empowered = true;
            true
        } else {
            false
        }
    }
    
    /// Consume empowerment (call when using Q/W/E while empowered)
    pub fn consume_empower(&mut self) -> bool {
        if self.is_empowered {
            self.is_empowered = false;
            true
        } else {
            false
        }
    }
    
    /// Get damage for cone Q (with empowered missing HP damage)
    pub fn cone_damage(&self, target_hp_ratio: f32) -> f32 {
        let base = self.config.cone_damage;
        if self.is_empowered {
            // Missing HP damage: bonus based on how low target is
            let missing_ratio = (1.0 - target_hp_ratio).max(0.0);
            base + base * missing_ratio * 0.5  // Up to +50% damage
        } else {
            base
        }
    }
    
    /// Get heal amount for cone Q (only when empowered)
    pub fn cone_heal(&self, target_hp_ratio: f32) -> f32 {
        if !self.is_empowered {
            return 0.0;
        }
        let base = self.config.cone_heal_base;
        let missing_ratio = (1.0 - target_hp_ratio).max(0.0);
        base * (1.0 + missing_ratio * self.config.cone_heal_missing_hp_bonus)
    }
    
    /// Get speed modifier for tether (doubled when empowered)
    pub fn tether_speed_mod(&self) -> f32 {
        let base = self.config.tether_speed_modifier;
        if self.is_empowered { base * 2.0 } else { base }
    }
}

impl Default for MysticAbilities {
    fn default() -> Self {
        Self::new()
    }
}
