//! Application - Main game loop and window management
//!
//! The App struct orchestrates the game loop, handling window events
//! and coordinating between the renderer, camera, and game systems.

use std::sync::Arc;
use glam::Vec3;
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowAttributes, WindowId},
};

use super::{Camera, CameraUniform, Mesh, BasicPipeline, Renderer, Time};
use super::collision::{Wall, create_plus_walls, resolve_collision};
use super::entity::{EntityManager, Team};
use super::ability::AbilityLoadout;
use super::projectile::{Projectile, ProjectileManager};
use super::minion::{Minion, MinionType, MinionManager, MinionState};
use super::spawner::{LaneSpawner, SpawnerManager};
use super::hud::{HudPipeline, HudRect, HudMesh, HudVertex, create_left_score_bar, create_right_score_bar, create_health_bar, create_cooldown_icon};

/// Main application state
pub struct App {
    title: String,
    initial_size: (u32, u32),
}

/// Capture point ownership
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CaptureState {
    Neutral,   // Gray
    Ally,      // Blue (player's team)
    Enemy,     // Red
}

impl CaptureState {
    fn color(&self) -> [f32; 3] {
        match self {
            CaptureState::Neutral => [0.5, 0.5, 0.5],   // Gray
            CaptureState::Ally => [0.2, 0.4, 0.9],      // Blue
            CaptureState::Enemy => [0.9, 0.2, 0.2],     // Red
        }
    }
}

/// A capture point in the game
struct CapturePoint {
    position: Vec3,
    capture_radius: f32,
    state: CaptureState,
    ally_progress: f32,   // 0.0 to 1.0 ally capture progress
    enemy_progress: f32,  // 0.0 to 1.0 enemy capture progress
}

impl CapturePoint {
    fn new(x: f32, z: f32, radius: f32) -> Self {
        Self {
            position: Vec3::new(x, 2.0, z),
            capture_radius: radius,
            state: CaptureState::Neutral,
            ally_progress: 0.0,
            enemy_progress: 0.0,
        }
    }
    
    /// Get display progress (ally is positive, enemy is negative direction)
    fn display_progress(&self) -> f32 {
        match self.state {
            CaptureState::Ally => self.ally_progress,
            CaptureState::Enemy => self.enemy_progress,
            CaptureState::Neutral => self.ally_progress.max(self.enemy_progress),
        }
    }

    fn is_player_inside(&self, player_pos: Vec3) -> bool {
        let dx = player_pos.x - self.position.x;
        let dz = player_pos.z - self.position.z;
        let dist_sq = dx * dx + dz * dz;
        dist_sq < self.capture_radius * self.capture_radius
    }
}

/// Runtime state
struct AppState {
    window: Arc<Window>,
    renderer: Renderer,
    pipeline: BasicPipeline,
    camera: Camera,
    camera_uniform: CameraUniform,
    ground: Mesh,
    lane_meshes: Vec<Mesh>,
    wall_meshes: Vec<Mesh>,
    walls: Vec<Wall>,
    capture_points: Vec<CapturePoint>,
    capture_positions: Vec<(f32, f32)>,
    player_pos: Vec3,
    player_facing: Vec3,
    player_health: f32,
    player_max_health: f32,
    player_attack_cooldown: f32,
    /// Input state: (w, s, a, d) pressed
    keys_pressed: (bool, bool, bool, bool),
    /// Cursor position in screen coordinates
    cursor_pos: (f32, f32),
    /// Aim direction (from player toward cursor in world space)
    aim_direction: Vec3,
    time: Time,
    // Game state
    game_timer: f32,
    score_timer: f32,     // Timer for score ticks
    ally_score: f32,      // 0.0 to MAX_SCORE
    enemy_score: f32,     // 0.0 to MAX_SCORE
    // Gameplay systems
    entity_mgr: EntityManager,
    character: super::character::CharacterType,
    abilities: AbilityLoadout,
    mystic_abilities: super::ability::MysticAbilities,
    buff_manager: super::buff::BuffManager,
    tether_manager: super::tether::TetherManager,
    // Mystic visual effects
    player_shield: f32,           // Current shield amount
    player_shield_max: f32,       // Max shield for display
    cone_flash_timer: f32,        // Timer for Q cone visual (animates 0.0 -> 0.3)
    cone_flash_direction: Vec3,   // Direction of cone flash
    active_tether: Option<(Vec3, bool)>,  // (target_pos, is_ally) - None if no tether
    tether_target_entity: Option<usize>,  // Index of tethered minion
    tether_timer: f32,            // Timer for tether line visual
    shield_target_pos: Option<Vec3>, // Position for shield sphere visual
    shield_sphere_timer: f32,     // Timer for shield sphere animation
    projectiles: ProjectileManager,
    minions: MinionManager,
    spawners: SpawnerManager,
    // HUD
    hud_pipeline: HudPipeline,
    // Instanced rendering (optimization)
    instanced_pipeline: super::pipeline::InstancedPipeline,
    unit_cube: super::instance::UnitCube,
    minion_instances: super::instance::InstanceBuffer,
    projectile_instances: super::instance::InstanceBuffer,
    // Spatial partitioning (optimization)
    spatial_grid: super::spatial::SpatialGrid,
}

const PLAYER_SPEED: f32 = 40.0;
const PLAYER_RADIUS: f32 = 3.0;
const PLAYER_DAMAGE: f32 = 10.0;
const CAPTURE_POINT_RADIUS: f32 = 25.0;
const RING_OUTER_RADIUS: f32 = 25.0;
const MAX_SCORE: f32 = 100.0;
const SCORE_TICK_INTERVAL: f32 = 5.0;  // Seconds between score ticks
const RING_INNER_RADIUS: f32 = 18.0;
const CAPTURE_TIME: f32 = 2.0;
const BLINK_RANGE: f32 = 50.0;  // Roughly capture point diameter

impl App {
    pub fn new(title: &str, width: u32, height: u32) -> Self {
        Self {
            title: title.to_string(),
            initial_size: (width, height),
        }
    }
    
    pub fn run(self) {
        self.run_with_network(super::network::NetworkManager::offline())
    }
    
    pub fn run_with_network(self, network: super::network::NetworkManager) {
        let event_loop = EventLoop::new().expect("Failed to create event loop");
        event_loop.set_control_flow(ControlFlow::Poll);
        
        let mut handler = AppHandler {
            app: self,
            state: None,
            network,
        };
        
        event_loop.run_app(&mut handler).expect("Event loop error");
    }
}

struct AppHandler {
    app: App,
    state: Option<AppState>,
    network: super::network::NetworkManager,
}

impl ApplicationHandler for AppHandler {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() {
            let window_attrs = WindowAttributes::default()
                .with_title(&self.app.title)
                .with_inner_size(LogicalSize::new(
                    self.app.initial_size.0,
                    self.app.initial_size.1,
                ));
            
            let window = Arc::new(
                event_loop
                    .create_window(window_attrs)
                    .expect("Failed to create window")
            );
            
            log::info!(
                "Window created: {}x{}",
                self.app.initial_size.0,
                self.app.initial_size.1
            );
            
            let renderer = Renderer::new(Arc::clone(&window));
            let pipeline = BasicPipeline::new(renderer.device(), renderer.format());
            
            // Player spawns at team base (left side)
            let player_pos = Vec3::new(-280.0, 2.0, 0.0);
            let player_facing = Vec3::new(0.0, 0.0, -1.0);  // Facing forward
            
            let size = renderer.size();
            let aspect = size.0 as f32 / size.1 as f32;
            let camera = Camera::new_moba(player_pos, 250.0, 30.0, aspect);  // More top-down (0=vertical)
            let camera_uniform = CameraUniform::new();
            
            // Ground plane - 700 x 700
            let ground = Mesh::new(
                renderer.device(),
                &create_ground_vertices(700.0, [0.2, 0.35, 0.2]),
                &[0, 1, 2, 0, 2, 3],
            );
            
            // Capture points - expanded pentagon (radius ~280 units)
            let capture_positions: Vec<(f32, f32)> = vec![
                (0.0, -280.0),      // North
                (266.0, -86.0),     // Northeast
                (164.0, 227.0),     // Southeast
                (-164.0, 227.0),    // Southwest
                (-266.0, -86.0),    // Northwest
            ];
            
            let capture_points: Vec<CapturePoint> = capture_positions
                .iter()
                .map(|&(x, z)| CapturePoint::new(x, z, CAPTURE_POINT_RADIUS))
                .collect();
            
            // Create lanes connecting capture points - tan/brown for visibility
            let lane_color = [0.45, 0.4, 0.3]; // Tan/brown - visible against green
            let lane_width = 20.0;  // Wider lanes
            let lane_y = 0.2;  // Higher above ground
            
            // Connect each point to its neighbors and to center
            let mut lane_meshes = Vec::new();
            let center = [0.0, 0.0];
            let marker_color = [0.6, 0.55, 0.45]; // Light tan markers
            let marker_spacing = 25.0;
            
            for i in 0..capture_positions.len() {
                let (x1, z1) = capture_positions[i];
                let next = (i + 1) % capture_positions.len();
                let (x2, z2) = capture_positions[next];
                
                // Lane to next point (around the pentagon)
                lane_meshes.push(Mesh::lane(
                    renderer.device(),
                    [x1, z1],
                    [x2, z2],
                    lane_width,
                    lane_y,
                    lane_color,
                ));
                
                // Add edge markers for this lane (skip near capture zones)
                let markers = Mesh::lane_markers(
                    renderer.device(),
                    [x1, z1],
                    [x2, z2],
                    lane_width,
                    lane_y,
                    marker_color,
                    marker_spacing,
                    40.0,  // Exclusion radius around capture points
                );
                lane_meshes.extend(markers);
                
                // Lane from point to center
                lane_meshes.push(Mesh::lane(
                    renderer.device(),
                    [x1, z1],
                    center,
                    lane_width,
                    lane_y,
                    lane_color,
                ));
                
                // Add edge markers for center lane (skip near capture zones)
                let center_markers = Mesh::lane_markers(
                    renderer.device(),
                    [x1, z1],
                    center,
                    lane_width,
                    lane_y,
                    marker_color,
                    marker_spacing,
                    40.0,  // Exclusion radius
                );
                lane_meshes.extend(center_markers);
            }
            
            // Plus-shaped wall in center - MOBA scale
            let walls = create_plus_walls(0.0, 0.0, 60.0, 10.0);
            
            let wall_color = [0.5, 0.4, 0.35];
            let wall_height = 8.0;
            let wall_meshes: Vec<Mesh> = walls
                .iter()
                .map(|wall| {
                    Mesh::wall_box(
                        renderer.device(),
                        wall.aabb.min.0,
                        wall.aabb.max.0,
                        wall.aabb.min.1,
                        wall.aabb.max.1,
                        wall_height,
                        wall_color,
                    )
                })
                .collect();
            
            log::info!(
                "Created scene: {} capture points, {} lanes, {} walls",
                capture_points.len(),
                lane_meshes.len(),
                walls.len()
            );
            
            let time = Time::new();
            
            // Initialize new gameplay systems
            let mut entity_mgr = EntityManager::new();
            let abilities = AbilityLoadout::new();
            let projectiles = ProjectileManager::new();
            let minions = MinionManager::new();
            let mut spawners = SpawnerManager::new();
            spawners.setup_dominion(&capture_positions);
            
            // Create GPU-dependent components before moving renderer
            let hud_pipeline = HudPipeline::new(renderer.device(), renderer.surface_format());
            let instanced_pipeline = super::pipeline::InstancedPipeline::new(renderer.device(), renderer.surface_format());
            let unit_cube = super::instance::UnitCube::new(renderer.device());
            let minion_instances = super::instance::InstanceBuffer::new(renderer.device(), 200);
            let projectile_instances = super::instance::InstanceBuffer::new(renderer.device(), 50);
            let spatial_grid = super::spatial::SpatialGrid::new(50.0);
            
            self.state = Some(AppState {
                window,
                renderer,
                pipeline,
                camera,
                camera_uniform,
                ground,
                lane_meshes,
                wall_meshes,
                walls,
                capture_points,
                capture_positions,
                player_pos,
                player_facing,
                player_health: 100.0,
                player_max_health: 100.0,
                player_attack_cooldown: 0.0,
                keys_pressed: (false, false, false, false),
                cursor_pos: (0.0, 0.0),
                aim_direction: Vec3::new(0.0, 0.0, -1.0),
                time,
                game_timer: 0.0,
                score_timer: 0.0,
                ally_score: 0.0,
                enemy_score: 0.0,
                entity_mgr,
                character: super::character::CharacterType::Striker,
                abilities,
                mystic_abilities: super::ability::MysticAbilities::new(),
                buff_manager: super::buff::BuffManager::new(),
                tether_manager: super::tether::TetherManager::new(),
                // Mystic visual effects
                player_shield: 0.0,
                player_shield_max: 0.0,
                cone_flash_timer: 0.0,
                cone_flash_direction: Vec3::Z,
                active_tether: None,
                tether_target_entity: None,
                tether_timer: 0.0,
                shield_target_pos: None,
                shield_sphere_timer: 0.0,
                projectiles,
                minions,
                spawners,
                hud_pipeline,
                // Instanced rendering (optimization)
                instanced_pipeline,
                unit_cube,
                minion_instances,
                projectile_instances,
                // Spatial partitioning (optimization)
                spatial_grid,
            });
        }
    }
    
    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(state) = &mut self.state else {
            return;
        };
        
        match event {
            WindowEvent::CloseRequested => {
                log::info!("Window close requested");
                event_loop.exit();
            }
            
            WindowEvent::Resized(physical_size) => {
                let new_size = (physical_size.width, physical_size.height);
                state.renderer.resize(new_size);
                if new_size.0 > 0 && new_size.1 > 0 {
                    state.camera.set_aspect(new_size.0 as f32 / new_size.1 as f32);
                }
            }
            
            WindowEvent::RedrawRequested => {
                state.time.update();
                let dt = state.time.delta_secs();
                
                // =====================================================
                // NETWORK: Poll for messages
                // =====================================================
                let network_events = self.network.poll();
                for event in network_events {
                    match event {
                        super::network::NetworkEvent::ClientMessage(addr, msg) => {
                            // Host: handle client messages
                            match msg {
                                super::network::ClientMessage::Join { name, character, team } => {
                                    if let Some(id) = self.network.handle_join(addr, name.clone(), character, team) {
                                        // Send welcome
                                        let welcome = super::network::ServerMessage::Welcome {
                                            player_id: id,
                                            player_count: self.network.player_count() as u8,
                                        };
                                        let data = bincode::serialize(&welcome).unwrap();
                                        let packet = laminar::Packet::reliable_ordered(addr, data, Some(0));
                                        if let Some(socket) = &mut self.network.socket {
                                            let _ = socket.send(packet);
                                        }
                                        log::info!("Sent welcome to player {}", id);
                                    }
                                }
                                super::network::ClientMessage::Input(input) => {
                                    // Update remote player input
                                    for player in &mut self.network.remote_players {
                                        if player.addr == addr {
                                            player.last_input = input;
                                            break;
                                        }
                                    }
                                }
                                super::network::ClientMessage::Disconnect => {
                                    log::info!("Player disconnected: {}", addr);
                                }
                                super::network::ClientMessage::Ping(_) => {}
                            }
                        }
                        super::network::NetworkEvent::ServerMessage(msg) => {
                            // Client: handle server messages
                            match msg {
                                super::network::ServerMessage::Welcome { player_id, player_count } => {
                                    self.network.local_player_id = player_id;
                                    log::info!("Connected as Player {} ({} players total)", player_id, player_count);
                                }
                                super::network::ServerMessage::PlayerJoined { player_id, name, .. } => {
                                    log::info!("Player {} ({}) joined", player_id, name);
                                }
                                super::network::ServerMessage::GameState(_game_state) => {
                                    // TODO: Apply received game state
                                }
                                super::network::ServerMessage::PlayerLeft { player_id } => {
                                    log::info!("Player {} left", player_id);
                                }
                                super::network::ServerMessage::Pong { .. } => {}
                            }
                        }
                        super::network::NetworkEvent::Disconnected(addr) => {
                            self.network.remote_players.retain(|p| p.addr != addr);
                        }
                    }
                }
                
                // Update game timer
                state.game_timer += dt;
                state.score_timer += dt;
                
                // Update Mystic charge regeneration
                if state.character.is_mystic() {
                    state.mystic_abilities.update();
                }
                
                // Update Mystic visual effects
                // Shield decay (3 second duration)
                if state.player_shield > 0.0 {
                    let shield_decay = state.player_shield_max / 3.0;  // Decay over 3 seconds
                    state.player_shield = (state.player_shield - shield_decay * dt).max(0.0);
                }
                
                // Shield sphere visual decay (0.3 sec animation)
                if state.shield_sphere_timer > 0.0 {
                    state.shield_sphere_timer -= dt;
                    if state.shield_sphere_timer <= 0.0 {
                        state.shield_target_pos = None;
                    }
                }
                
                // Cone flash decay (animates over 0.25 sec)
                if state.cone_flash_timer > 0.0 {
                    state.cone_flash_timer -= dt;
                }
                
                // Tether line decay (0.4 sec)
                if state.tether_timer > 0.0 {
                    state.tether_timer -= dt;
                    if state.tether_timer <= 0.0 {
                        state.active_tether = None;
                        state.tether_target_entity = None;
                    }
                }
                
                // Score tick: 1 point per captured point every SCORE_TICK_INTERVAL seconds
                if state.score_timer >= SCORE_TICK_INTERVAL {
                    state.score_timer = 0.0;
                    
                    let ally_captured = state.capture_points.iter()
                        .filter(|cp| cp.state == CaptureState::Ally)
                        .count() as f32;
                    let enemy_captured = state.capture_points.iter()
                        .filter(|cp| cp.state == CaptureState::Enemy)
                        .count() as f32;
                    
                    state.ally_score = (state.ally_score + ally_captured).min(MAX_SCORE);
                    state.enemy_score = (state.enemy_score + enemy_captured).min(MAX_SCORE);
                }
                
                // Calculate velocity from key states
                // W = forward (-Z), S = backward (+Z), A = left (-X), D = right (+X)
                let (w, s, a, d) = state.keys_pressed;
                let vel_x = (if d { 1.0 } else { 0.0 }) + (if a { -1.0 } else { 0.0 });
                let vel_z = (if s { 1.0 } else { 0.0 }) + (if w { -1.0 } else { 0.0 });
                
                // Move player with collision and update facing direction
                if vel_x != 0.0 || vel_z != 0.0 {
                    // Update facing direction based on movement
                    state.player_facing = Vec3::new(vel_x, 0.0, vel_z).normalize();
                    
                    let speed = PLAYER_SPEED * dt;
                    let new_pos = Vec3::new(
                        state.player_pos.x + vel_x * speed,
                        state.player_pos.y,
                        state.player_pos.z + vel_z * speed,
                    );
                    state.player_pos = resolve_collision(
                        state.player_pos,
                        new_pos,
                        PLAYER_RADIUS,
                        &state.walls,
                    );
                }
                
                // Update spawners (spawn minion waves)
                state.spawners.update(&mut state.entity_mgr, &mut state.minions);
                
                // Update minions (movement)
                state.minions.update(dt);
                
                // Update minion combat
                state.minions.update_combat();
                
                // Update projectiles
                state.projectiles.update(dt);
                
                // Check projectile-minion collisions
                for proj in &mut state.projectiles.projectiles {
                    if !proj.is_active {
                        continue;
                    }
                    
                    for minion in &mut state.minions.minions {
                        if !minion.is_alive() {
                            continue;
                        }
                        
                        // Only hit enemy minions
                        if !proj.team.is_enemy_of(minion.team()) {
                            continue;
                        }
                        
                        // Check collision
                        let dist = (minion.position() - proj.position).length();
                        if dist < proj.width + 3.0 {  // 3.0 = minion radius approx
                            minion.take_damage(proj.damage);
                            proj.is_active = false;  // Projectile consumed
                            break;
                        }
                    }
                }
                
                // Tick player attack cooldown
                if state.player_attack_cooldown > 0.0 {
                    state.player_attack_cooldown -= dt;
                }
                
                // Check capture points for player and minions
                for cp in &mut state.capture_points {
                    // Count entities on point
                    let player_inside = cp.is_player_inside(state.player_pos);
                    let ally_minions_inside = state.minions.iter()
                        .filter(|m| m.team() == Team::Ally && cp.is_player_inside(m.position()))
                        .count();
                    let enemy_minions_inside = state.minions.iter()
                        .filter(|m| m.team() == Team::Enemy && cp.is_player_inside(m.position()))
                        .count();
                    
                    // Player captures fast, minions capture at 1/4 speed
                    let ally_capture = if player_inside { dt / CAPTURE_TIME } 
                                       else if ally_minions_inside > 0 { dt / (CAPTURE_TIME * 4.0) }
                                       else { 0.0 };
                    let enemy_capture = if enemy_minions_inside > 0 { dt / (CAPTURE_TIME * 4.0) }
                                        else { 0.0 };
                    
                    // Increase progress for capturing team
                    if ally_capture > 0.0 && cp.state != CaptureState::Ally {
                        cp.ally_progress = (cp.ally_progress + ally_capture).min(1.0);
                        // Reduce enemy progress when ally captures
                        cp.enemy_progress = (cp.enemy_progress - ally_capture * 0.5).max(0.0);
                    }
                    if enemy_capture > 0.0 && cp.state != CaptureState::Enemy {
                        cp.enemy_progress = (cp.enemy_progress + enemy_capture).min(1.0);
                        // Reduce ally progress when enemy captures
                        cp.ally_progress = (cp.ally_progress - enemy_capture * 0.5).max(0.0);
                    }
                    
                    // Check for capture completion
                    if cp.ally_progress >= 1.0 && cp.state != CaptureState::Ally {
                        cp.state = CaptureState::Ally;
                        cp.enemy_progress = 0.0;  // Reset enemy progress
                    }
                    if cp.enemy_progress >= 1.0 && cp.state != CaptureState::Enemy {
                        cp.state = CaptureState::Enemy;
                        cp.ally_progress = 0.0;  // Reset ally progress
                    }
                    
                    // Decay progress if no one capturing (neutral only)
                    if cp.state == CaptureState::Neutral {
                        if ally_capture == 0.0 && cp.ally_progress > 0.0 {
                            cp.ally_progress = (cp.ally_progress - dt / (CAPTURE_TIME * 2.0)).max(0.0);
                        }
                        if enemy_capture == 0.0 && cp.enemy_progress > 0.0 {
                            cp.enemy_progress = (cp.enemy_progress - dt / (CAPTURE_TIME * 2.0)).max(0.0);
                        }
                    }
                }
                
                // Separate pass: Handle minion state at capture points
                for minion in state.minions.minions.iter_mut() {
                    let mpos = minion.position();
                    
                    // Only process if minion has a current waypoint
                    if minion.current_waypoint >= minion.waypoints.len() {
                        continue;
                    }
                    
                    let current_waypoint = minion.waypoints[minion.current_waypoint];
                    
                    // Check if minion is on the capture point that matches its current waypoint
                    for cp in &state.capture_points {
                        // Only process if this capture point is the minion's current target
                        let cp_pos_2d = glam::Vec2::new(cp.position.x, cp.position.z);
                        let wp_pos_2d = glam::Vec2::new(current_waypoint.x, current_waypoint.z);
                        if (cp_pos_2d - wp_pos_2d).length() > 5.0 {
                            continue;  // This capture point isn't the current waypoint
                        }
                        
                        if !cp.is_player_inside(mpos) {
                            continue;
                        }
                        
                        // Ally minion logic
                        if minion.team() == Team::Ally {
                            if cp.state == CaptureState::Ally {
                                // Point is already friendly -> advance waypoint and keep moving
                                minion.current_waypoint += 1;
                                minion.state = MinionState::Moving;
                            } else {
                                // Point is neutral or enemy -> stop and capture
                                minion.state = MinionState::Capturing;
                            }
                        }
                        
                        // Enemy minion logic
                        if minion.team() == Team::Enemy {
                            if cp.state == CaptureState::Enemy {
                                // Point is already friendly -> advance waypoint and keep moving
                                minion.current_waypoint += 1;
                                minion.state = MinionState::Moving;
                            } else {
                                // Point is neutral or ally -> stop and capture
                                minion.state = MinionState::Capturing;
                            }
                        }
                        
                        break;  // Only process one capture point per minion
                    }
                }
                
                // Contested capture point damage
                // Minions take damage when: capturing enemy point OR enemies present on same point
                let capture_damage = 2.0 * dt;  // 2 HP per second
                for cp in &state.capture_points {
                    // Count minions of each team on this point
                    let ally_on_point: Vec<usize> = state.minions.minions.iter()
                        .enumerate()
                        .filter(|(_, m)| m.team() == Team::Ally && m.is_alive() && cp.is_player_inside(m.position()))
                        .map(|(i, _)| i)
                        .collect();
                    
                    let enemy_on_point: Vec<usize> = state.minions.minions.iter()
                        .enumerate()
                        .filter(|(_, m)| m.team() == Team::Enemy && m.is_alive() && cp.is_player_inside(m.position()))
                        .map(|(i, _)| i)
                        .collect();
                    
                    // Contested: both teams present -> all take damage
                    if !ally_on_point.is_empty() && !enemy_on_point.is_empty() {
                        for i in ally_on_point.iter().chain(enemy_on_point.iter()) {
                            state.minions.minions[*i].take_damage(capture_damage);
                        }
                    } else {
                        // Ally capturing enemy point -> ally takes damage
                        if cp.state == CaptureState::Enemy && !ally_on_point.is_empty() {
                            for i in &ally_on_point {
                                state.minions.minions[*i].take_damage(capture_damage);
                            }
                        }
                        // Enemy capturing ally point -> enemy takes damage  
                        if cp.state == CaptureState::Ally && !enemy_on_point.is_empty() {
                            for i in &enemy_on_point {
                                state.minions.minions[*i].take_damage(capture_damage);
                            }
                        }
                    }
                }
                
                // Camera follows player
                state.camera.follow(Vec3::new(state.player_pos.x, 0.0, state.player_pos.z));
                state.camera_uniform.update(&state.camera);
                state.pipeline.update_camera(state.renderer.queue(), &state.camera_uniform);
                
                // Build screen-space HUD elements
                let mut hud_rects: Vec<HudRect> = Vec::new();
                
                // Score bars at top of screen (side by side)
                // Left score bar: ally (fills left to right)
                hud_rects.extend(create_left_score_bar(
                    0.15, 0.02,   // x, y (screen coords 0-1)
                    0.30, 0.025,  // width, height
                    state.ally_score / MAX_SCORE,
                ));
                // Right score bar: enemy (fills right to left)
                hud_rects.extend(create_right_score_bar(
                    0.55, 0.02,
                    0.30, 0.025,
                    state.enemy_score / MAX_SCORE,
                ));
                
                // Player health bar at bottom center
                hud_rects.extend(create_health_bar(
                    0.35, 0.93,   // x, y
                    0.30, 0.025,  // width, height
                    state.player_health / state.player_max_health,
                ));
                
                // Ability cooldown icons at bottom
                let q_cooldown = state.abilities.skillshot_cooldown.remaining_ratio();
                let e_cooldown = state.abilities.blink_cooldown.remaining_ratio();
                let r_cooldown = state.abilities.ultimate_cooldown.remaining_ratio();
                
                // Check if Mystic is empowered (for glow effect)
                let is_empowered = state.character.is_mystic() && state.mystic_abilities.is_empowered;
                
                // Q ability (skillshot) - glow bright when empowered
                let q_color = if is_empowered {
                    [1.0, 1.0, 0.4]  // Bright yellow glow when empowered
                } else {
                    [0.3, 0.6, 0.9]  // Normal blue
                };
                hud_rects.extend(create_cooldown_icon(
                    0.42, 0.85,  // x, y
                    0.04,         // size
                    q_cooldown,
                    q_color,
                ));
                
                // E ability (blink/tether) - glow bright when empowered
                let e_color = if is_empowered {
                    [1.0, 1.0, 0.4]  // Bright yellow glow when empowered
                } else {
                    [0.9, 0.6, 0.3]  // Normal orange
                };
                hud_rects.extend(create_cooldown_icon(
                    0.50, 0.85,
                    0.04,
                    e_cooldown,
                    e_color,
                ));
                
                // R ability (ultimate) - stays purple
                hud_rects.extend(create_cooldown_icon(
                    0.58, 0.85,
                    0.04,
                    r_cooldown,
                    [0.8, 0.2, 0.8],  // Purple for R
                ));
                
                // Build HUD mesh from all rects
                let hud_vertices: Vec<HudVertex> = hud_rects.iter()
                    .flat_map(|r| r.to_vertices())
                    .collect();
                let hud_mesh = HudMesh::from_vertices(
                    state.renderer.device(),
                    state.renderer.queue(),
                    &hud_vertices,
                );
                
                // Create meshes for current frame (use character color and size)
                let char_stats = state.character.stats();
                let player_mesh = Mesh::cube_3d(
                    state.renderer.device(),
                    state.player_pos.to_array(),
                    char_stats.size,
                    state.character.color(),
                );
                
                // Player health bar (in front of player, in world space)
                let player_health_bar = Mesh::progress_bar(
                    state.renderer.device(),
                    [state.player_pos.x, state.player_pos.y + 1.0, state.player_pos.z - 8.0],  // In front (-Z is north)
                    10.0,  // Width
                    2.0,   // Height
                    state.player_health / state.player_max_health,
                    [0.1, 0.2, 0.1],  // Dark green background
                    [0.2, 0.8, 0.2],  // Bright green fill
                );
                
                // Shield bar (yellow, on top of health bar) - only if player has shield
                let shield_bar = if state.player_shield > 0.0 {
                    Some(Mesh::progress_bar(
                        state.renderer.device(),
                        [state.player_pos.x, state.player_pos.y + 1.0, state.player_pos.z - 10.0],  // Slightly in front of health
                        10.0,  // Width
                        2.0,   // Height
                        state.player_shield / state.player_shield_max.max(1.0),
                        [0.3, 0.3, 0.1],  // Dark yellow background
                        [1.0, 0.9, 0.2],  // Bright yellow fill
                    ))
                } else {
                    None
                };
                
                // Animated cone sweep effect for Mystic Q ability
                // Line sweeps from left to right edge of cone
                let cone_flash = if state.cone_flash_timer > 0.0 {
                    let dir = state.cone_flash_direction;
                    let pos = state.player_pos;
                    let range = state.mystic_abilities.config.cone_range;
                    let half_angle = state.mystic_abilities.config.cone_angle / 2.0;
                    
                    // Animation progress: 0.0 = start, 1.0 = end
                    let max_time = 0.25;
                    let progress = 1.0 - (state.cone_flash_timer / max_time).clamp(0.0, 1.0);
                    
                    // Sweep angle from left (-half_angle) to right (+half_angle)
                    let sweep_angle = -half_angle + (progress * 2.0 * half_angle);
                    let sweep_dir = glam::Quat::from_rotation_y(sweep_angle) * dir;
                    
                    // Line from player (short) to edge (long), grows with progress
                    let line_start = pos + Vec3::new(0.0, 0.5, 0.0);
                    let line_length = range * (0.3 + 0.7 * progress);  // Grows as it sweeps
                    let line_end = pos + sweep_dir * line_length + Vec3::new(0.0, 0.5, 0.0);
                    
                    // Teal color
                    let color = [0.2, 0.9, 0.8];
                    
                    // Create a thin quad for the line
                    Some(Mesh::line_3d(
                        state.renderer.device(),
                        line_start.to_array(),
                        line_end.to_array(),
                        0.8,  // Line thickness
                        color,
                    ))
                } else {
                    None
                };
                
                // Tether line between player and target
                let tether_line = if state.tether_timer > 0.0 {
                    if let Some((target_pos, is_ally)) = state.active_tether {
                        let color = if is_ally {
                            [0.3, 0.8, 1.0]  // Blue for ally
                        } else {
                            [1.0, 0.3, 0.3]  // Red for enemy
                        };
                        let start = state.player_pos + Vec3::new(0.0, 3.0, 0.0);
                        let end = target_pos + Vec3::new(0.0, 3.0, 0.0);
                        
                        Some(Mesh::line_3d(
                            state.renderer.device(),
                            start.to_array(),
                            end.to_array(),
                            0.5,  // Line thickness
                            color,
                        ))
                    } else {
                        None
                    }
                } else {
                    None
                };
                
                // Shield sphere around target (simple ring representation)
                let shield_sphere = if state.shield_sphere_timer > 0.0 {
                    if let Some(target_pos) = state.shield_target_pos {
                        let alpha = (state.shield_sphere_timer / 0.5).clamp(0.0, 1.0);
                        // Yellow shield color
                        let color = [1.0 * alpha, 0.9 * alpha, 0.2 * alpha];
                        
                        Some(Mesh::ring(
                            state.renderer.device(),
                            [target_pos.x, target_pos.y + 3.0, target_pos.z],
                            6.0,   // Outer radius
                            5.0,   // Inner radius
                            0.5,
                            16,
                            color,
                        ))
                    } else {
                        None
                    }
                } else {
                    None
                };
                
                // Create capture point rings (just color-change, no progress fill for now)
                let ring_meshes: Vec<Mesh> = state.capture_points
                    .iter()
                    .map(|cp| {
                        Mesh::ring(
                            state.renderer.device(),
                            cp.position.to_array(),
                            RING_OUTER_RADIUS,
                            RING_INNER_RADIUS,
                            0.5,
                            32,
                            cp.state.color(),
                        )
                    })
                    .collect();
                
                // Create progress bars above each capture ring
                let progress_bars: Vec<Mesh> = state.capture_points
                    .iter()
                    .map(|cp| {
                        // Position bar above and behind the ring
                        let bar_pos = [
                            cp.position.x,
                            cp.position.y + 5.0,  // Above the ring
                            cp.position.z - RING_OUTER_RADIUS - 2.0,  // Behind the ring
                        ];
                        let fill_color = cp.state.color();  // Use the capture state color
                        Mesh::progress_bar(
                            state.renderer.device(),
                            bar_pos,
                            12.0,  // Width
                            2.0,   // Height (depth)
                            cp.display_progress(),
                            [0.3, 0.3, 0.3],  // Dark gray background
                            fill_color,
                        )
                    })
                    .collect();
                
                // Update window title with game info
                if state.time.frame_count() % 60 == 0 {
                    let captured = state.capture_points.iter()
                        .filter(|cp| cp.state == CaptureState::Ally)
                        .count();
                    let enemy_captured = state.capture_points.iter()
                        .filter(|cp| cp.state == CaptureState::Enemy)
                        .count();
                    let mins = (state.game_timer / 60.0) as u32;
                    let secs = (state.game_timer % 60.0) as u32;
                    state.window.set_title(&format!(
                        "{} | {:02}:{:02} | Blue:{} Red:{} | HP:{} | Points: {}-{}",
                        self.app.title,
                        mins, secs,
                        state.ally_score as u32,
                        state.enemy_score as u32,
                        state.player_health as u32,
                        captured,
                        enemy_captured,
                    ));
                }
                
                // Update minion instance buffer (OPTIMIZATION: no per-frame GPU allocation)
                let minion_instance_data: Vec<super::instance::InstanceData> = state.minions.iter()
                    .map(|m| {
                        super::instance::InstanceData::new(
                            m.position().to_array(),
                            m.team().color(),
                            3.0,  // Scale
                        )
                    })
                    .collect();
                state.minion_instances.update(
                    state.renderer.device(),
                    state.renderer.queue(),
                    &minion_instance_data,
                );
                
                // Minion health bars still need per-frame creation for now (complex geometry)
                // TODO: Consider instanced progress bars or batched quads
                let minion_health_bars: Vec<Mesh> = state.minions.iter()
                    .map(|m| {
                        let pos = m.position();
                        let bar_pos = [pos.x, pos.y + 8.0, pos.z - 4.0];
                        let fill_color = if m.team() == Team::Ally {
                            [0.2, 0.8, 0.2]
                        } else {
                            [0.8, 0.2, 0.2]
                        };
                        Mesh::progress_bar(
                            state.renderer.device(),
                            bar_pos,
                            6.0,
                            1.0,
                            m.health() / m.max_health(),
                            [0.2, 0.2, 0.2],
                            fill_color,
                        )
                    })
                    .collect();
                
                // Update projectile instance buffer (OPTIMIZATION: no per-frame GPU allocation)
                // Scale based on projectile width (ultimate is wider = bigger visual)
                let projectile_instance_data: Vec<super::instance::InstanceData> = state.projectiles.iter()
                    .map(|p| {
                        super::instance::InstanceData::new(
                            p.position.to_array(),
                            p.team.color(),
                            p.width * 0.5,  // Scale based on width (Q=2, R=6)
                        )
                    })
                    .collect();
                state.projectile_instances.update(
                    state.renderer.device(),
                    state.renderer.queue(),
                    &projectile_instance_data,
                );
                
                // Collect all 3D meshes for basic pipeline
                // Note: minions and projectiles now use instanced rendering (separate draw call)
                let meshes: Vec<&Mesh> = std::iter::once(&state.ground)
                    .chain(state.lane_meshes.iter())
                    .chain(ring_meshes.iter())
                    .chain(progress_bars.iter())
                    .chain(state.wall_meshes.iter())
                    .chain(minion_health_bars.iter())  // Health bars still use basic pipeline
                    .chain(std::iter::once(&player_mesh))
                    .chain(std::iter::once(&player_health_bar))
                    .chain(shield_bar.iter())  // Yellow shield bar
                    .chain(cone_flash.iter())  // Mystic Q cone sweep
                    .chain(tether_line.iter())  // E tether line
                    .chain(shield_sphere.iter())  // E shield sphere ring
                    .collect();
                
                // Update instanced pipeline camera (must match basic pipeline)
                state.instanced_pipeline.update_camera(state.renderer.queue(), &state.camera_uniform);
                
                // Render scene: basic meshes + instanced entities + HUD
                match state.renderer.render_scene(
                    &state.pipeline,
                    &meshes,
                    &state.instanced_pipeline,
                    &state.unit_cube,
                    &state.minion_instances,
                    &state.projectile_instances,
                    &state.hud_pipeline,
                    &hud_mesh,
                ) {
                    Ok(_) => {}
                    Err(wgpu::SurfaceError::Lost) => {
                        let size = state.renderer.size();
                        state.renderer.resize(size);
                    }
                    Err(wgpu::SurfaceError::OutOfMemory) => {
                        log::error!("GPU out of memory!");
                        event_loop.exit();
                    }
                    Err(e) => {
                        log::warn!("Render error: {:?}", e);
                    }
                }
                
                state.window.request_redraw();
            }
            
            WindowEvent::KeyboardInput { event, .. } => {
                use winit::keyboard::{Key, NamedKey, PhysicalKey, KeyCode};
                
                let pressed = event.state.is_pressed();
                
                // Track key states for proper simultaneous input handling
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::KeyW) | PhysicalKey::Code(KeyCode::ArrowUp) => {
                        state.keys_pressed.0 = pressed;
                    }
                    PhysicalKey::Code(KeyCode::KeyS) | PhysicalKey::Code(KeyCode::ArrowDown) => {
                        state.keys_pressed.1 = pressed;
                    }
                    PhysicalKey::Code(KeyCode::KeyA) | PhysicalKey::Code(KeyCode::ArrowLeft) => {
                        state.keys_pressed.2 = pressed;
                    }
                    PhysicalKey::Code(KeyCode::KeyD) | PhysicalKey::Code(KeyCode::ArrowRight) => {
                        state.keys_pressed.3 = pressed;
                    }
                    // Q - Skillshot ability (fires toward cursor) or Mystic Cone
                    PhysicalKey::Code(KeyCode::KeyQ) => {
                        if pressed {
                            // Check if Mystic character - use cone ability
                            if state.character.is_mystic() && state.mystic_abilities.can_use_q() {
                                let direction = if state.aim_direction.length_squared() > 0.01 {
                                    state.aim_direction
                                } else {
                                    state.player_facing
                                };
                                
                                // Get entities in cone (enemies)
                                let minion_data: Vec<(glam::Vec3, f32)> = state.minions.iter()
                                    .filter(|m| m.team() == Team::Enemy)
                                    .map(|m| (m.position(), 3.0))
                                    .collect();
                                
                                let hits = super::collision::entities_in_cone(
                                    state.player_pos,
                                    direction,
                                    state.mystic_abilities.config.cone_angle,
                                    state.mystic_abilities.config.cone_range,
                                    &minion_data,
                                );
                                
                                let was_empowered = state.mystic_abilities.consume_empower();
                                let damage = if was_empowered {
                                    state.mystic_abilities.config.cone_damage * 1.5
                                } else {
                                    state.mystic_abilities.config.cone_damage
                                };
                                
                                // Apply damage to hit minions
                                let enemy_minions: Vec<usize> = state.minions.iter()
                                    .enumerate()
                                    .filter(|(_, m)| m.team() == Team::Enemy)
                                    .map(|(i, _)| i)
                                    .collect();
                                
                                let hit_count = hits.len();
                                for hit_idx in hits {
                                    if let Some(&minion_idx) = enemy_minions.get(hit_idx) {
                                        if let Some(minion) = state.minions.get_mut(minion_idx) {
                                            minion.take_damage(damage);
                                        }
                                    }
                                }
                                
                                // If empowered, also heal player
                                if was_empowered {
                                    let heal = state.mystic_abilities.config.cone_heal_base;
                                    state.player_health = (state.player_health + heal).min(state.player_max_health);
                                    log::info!("Empowered Cone! Healed for {:.0}", heal);
                                }
                                
                                state.mystic_abilities.q_cooldown.trigger();
                                
                                // Trigger cone flash visual
                                state.cone_flash_timer = 0.25;  // 250ms sweep animation
                                state.cone_flash_direction = direction;
                                
                                log::info!("Cone blast hit {} enemies!", hit_count);
                            }
                            // Standard skillshot for other characters
                            else if state.abilities.can_use_skillshot() {
                                if let Some(ref config) = state.abilities.skillshot {
                                    let direction = if state.aim_direction.length_squared() > 0.01 {
                                        state.aim_direction
                                    } else {
                                        state.player_facing
                                    };
                                    let projectile = Projectile::new(
                                        state.entity_mgr.generate_id(),
                                        state.entity_mgr.generate_id(),
                                        Team::Ally,
                                        state.player_pos,
                                        direction,
                                        config,
                                    );
                                    state.projectiles.spawn(projectile);
                                    state.abilities.skillshot_cooldown.trigger();
                                }
                            }
                        }
                    }
                    // E - Mystic Tether/Shield OR Blink for other characters
                    PhysicalKey::Code(KeyCode::KeyE) => {
                        if pressed {
                            // Mystic E - Tether to target (casts on nearest entity in aim direction)
                            if state.character.is_mystic() && state.mystic_abilities.e_cooldown.is_ready() {
                                // Find nearest minion in aim direction
                                let aim = state.aim_direction;
                                let pos = state.player_pos;
                                let range = 80.0;  // Tether range
                                
                                let mut best_target: Option<(usize, f32, bool)> = None;  // (idx, dist, is_ally)
                                
                                for (i, minion) in state.minions.iter().enumerate() {
                                    if !minion.is_alive() { continue; }
                                    
                                    let to_minion = minion.position() - pos;
                                    let dist = to_minion.length();
                                    
                                    if dist > range { continue; }
                                    
                                    // Check if in aim direction (within 60 degree cone)
                                    let dot = to_minion.normalize_or_zero().dot(aim);
                                    if dot > 0.5 {  // ~60 degree cone
                                        let is_ally = minion.team() == Team::Ally;
                                        match best_target {
                                            None => best_target = Some((i, dist, is_ally)),
                                            Some((_, prev_dist, _)) if dist < prev_dist => {
                                                best_target = Some((i, dist, is_ally));
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                                
                                if let Some((target_idx, _, is_ally)) = best_target {
                                    let target_pos = state.minions.iter().nth(target_idx)
                                        .map(|m| m.position())
                                        .unwrap_or(pos);
                                    
                                    let was_empowered = state.mystic_abilities.consume_empower();
                                    
                                    if is_ally {
                                        // Shield ally - give player shield instead for now
                                        let shield_amount = if was_empowered { 40.0 } else { 25.0 };
                                        state.player_shield = shield_amount;
                                        state.player_shield_max = shield_amount;
                                        // Shield sphere visual on target
                                        state.shield_target_pos = Some(target_pos);
                                        state.shield_sphere_timer = 0.5;  // 0.5 sec sphere animation
                                        log::info!("Shielded for {}!", shield_amount);
                                    } else {
                                        // Damage enemy
                                        let damage = if was_empowered { 30.0 } else { 15.0 };
                                        if let Some(minion) = state.minions.get_mut(target_idx) {
                                            minion.take_damage(damage);
                                        }
                                        log::info!("Tether damage {}!", damage);
                                    }
                                    
                                    // Set tether line visual
                                    state.active_tether = Some((target_pos, is_ally));
                                    state.tether_target_entity = Some(target_idx);
                                    state.tether_timer = 0.4;  // 0.4 sec tether line
                                    state.mystic_abilities.e_cooldown.trigger();
                                } else {
                                    log::info!("No target in range!");
                                }
                            }
                            // Other characters - Blink
                            else if state.abilities.can_use_blink() {
                                // Blink in facing direction
                                let new_pos = state.player_pos + state.player_facing * BLINK_RANGE;
                                // Apply collision check
                                state.player_pos = resolve_collision(
                                    state.player_pos,
                                    new_pos,
                                    PLAYER_RADIUS,
                                    &state.walls,
                                );
                                state.abilities.blink_cooldown.trigger();
                                log::info!("Blinked!");
                            }
                        }
                    }
                    // R - Ultimate ability (wide slow skillshot) or Mystic Empower
                    PhysicalKey::Code(KeyCode::KeyR) => {
                        if pressed {
                            // Mystic R - Empower next ability
                            if state.character.is_mystic() {
                                if state.mystic_abilities.use_empower() {
                                    log::info!(
                                        "EMPOWERED! Next ability enhanced. ({}/{} charges)",
                                        state.mystic_abilities.r_charges.charges(),
                                        state.mystic_abilities.r_charges.max_charges()
                                    );
                                } else {
                                    log::info!("Empower on cooldown or no charges!");
                                }
                            }
                            // Standard ultimate for other characters
                            else if state.abilities.can_use_ultimate() {
                                if let Some(ref config) = state.abilities.ultimate {
                                    let direction = if state.aim_direction.length_squared() > 0.01 {
                                        state.aim_direction
                                    } else {
                                        state.player_facing
                                    };
                                    let projectile = Projectile::new(
                                        state.entity_mgr.generate_id(),
                                        state.entity_mgr.generate_id(),
                                        Team::Ally,
                                        state.player_pos,
                                        direction,
                                        config,
                                    );
                                    state.projectiles.spawn(projectile);
                                    state.abilities.ultimate_cooldown.trigger();
                                    log::info!("ULTIMATE!");
                                }
                            }
                        }
                    }
                    // 1 - Select Striker
                    PhysicalKey::Code(KeyCode::Digit1) => {
                        if pressed && state.character != super::character::CharacterType::Striker {
                            state.character = super::character::CharacterType::Striker;
                            state.abilities = AbilityLoadout::striker();
                            let stats = state.character.stats();
                            state.player_max_health = stats.max_health;
                            state.player_health = state.player_health.min(stats.max_health);
                            log::info!("Switched to Striker!");
                        }
                    }
                    // 2 - Select Titan
                    PhysicalKey::Code(KeyCode::Digit2) => {
                        if pressed && state.character != super::character::CharacterType::Titan {
                            state.character = super::character::CharacterType::Titan;
                            state.abilities = AbilityLoadout::titan();
                            let stats = state.character.stats();
                            state.player_max_health = stats.max_health;
                            state.player_health = state.player_health.min(stats.max_health);
                            log::info!("Switched to Titan!");
                        }
                    }
                    // 3 - Select Mystic
                    PhysicalKey::Code(KeyCode::Digit3) => {
                        if pressed && state.character != super::character::CharacterType::Mystic {
                            state.character = super::character::CharacterType::Mystic;
                            state.abilities = AbilityLoadout::mystic();
                            state.mystic_abilities = super::ability::MysticAbilities::new();
                            let stats = state.character.stats();
                            state.player_max_health = stats.max_health;
                            state.player_health = state.player_health.min(stats.max_health);
                            log::info!("Switched to Mystic!");
                        }
                    }
                    _ => {}
                }
                
                if pressed && event.logical_key == Key::Named(NamedKey::Escape) {
                    event_loop.exit();
                }
            }
            
            WindowEvent::MouseWheel { delta: _, .. } => {
                // Camera zoom disabled - fixed distance
            }
            
            WindowEvent::CursorMoved { position, .. } => {
                state.cursor_pos = (position.x as f32, position.y as f32);
                
                // Calculate aim direction: from player toward cursor position
                // Simple approximation: map cursor to world XZ based on screen center
                let size = state.renderer.size();
                let center_x = size.0 as f32 / 2.0;
                let center_y = size.1 as f32 / 2.0;
                
                // Offset from screen center, scaled to approximate world coords
                // This is a simple approximation - in a real game you'd do proper raycasting
                let dx = (state.cursor_pos.0 - center_x) / 5.0;
                let dz = (state.cursor_pos.1 - center_y) / 5.0;  // Y on screen = Z in world
                
                let aim = Vec3::new(dx, 0.0, dz);
                if aim.length_squared() > 0.01 {
                    state.aim_direction = aim.normalize();
                }
            }
            
            _ => {}
        }
    }
}

fn create_ground_vertices(half_size: f32, color: [f32; 3]) -> [super::vertex::Vertex; 4] {
    use super::vertex::Vertex;
    [
        Vertex::new([-half_size, 0.0, half_size], color, [0.0, 1.0]),
        Vertex::new([half_size, 0.0, half_size], color, [1.0, 1.0]),
        Vertex::new([half_size, 0.0, -half_size], color, [1.0, 0.0]),
        Vertex::new([-half_size, 0.0, -half_size], color, [0.0, 0.0]),
    ]
}
