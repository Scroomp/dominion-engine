//! Engine module - Core game engine functionality
//! 
//! This module contains the low-level systems:
//! - Window management
//! - GPU rendering
//! - Input handling
//! - Time/frame management
//! - Collision detection
//! - Entity/Unit system
//! - Abilities and projectiles
//! - Minions and spawning

mod app;
pub mod camera;
pub mod collision;
pub mod depth;
pub mod mesh;
pub mod pipeline;
mod renderer;
mod time;
pub mod vertex;

// New entity/gameplay modules
pub mod entity;
pub mod unit;
pub mod ability;
pub mod projectile;
pub mod minion;
pub mod spawner;
pub mod hud;
pub mod spatial;
pub mod instance;
pub mod character;
pub mod buff;
pub mod tether;
pub mod network;

pub use app::App;
pub use camera::{Camera, CameraUniform};
pub use collision::{AABB, Wall, create_plus_walls, resolve_collision, entities_in_cone, entities_in_radius};
pub use depth::DepthBuffer;
pub use mesh::Mesh;
pub use pipeline::BasicPipeline;
pub use renderer::Renderer;
pub use time::Time;

// New exports
pub use entity::{EntityId, EntityData, EntityManager, Team};
pub use unit::UnitData;
pub use ability::{AbilityLoadout, SkillshotConfig, BlinkConfig, Cooldown, ChargedCooldown, MysticAbilities, MysticConfig};
pub use projectile::{Projectile, ProjectileManager};
pub use minion::{Minion, MinionType, MinionManager};
pub use spawner::{LaneSpawner, SpawnerManager};
pub use character::{CharacterType, CharacterStats};
pub use buff::{BuffType, Buff, EntityBuffs, BuffManager};
pub use tether::{Tether, TetherManager};
pub use network::{NetworkManager, NetworkMode, NetworkEvent, NetworkGameState, PlayerInput};
