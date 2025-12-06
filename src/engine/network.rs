//! Network Module - LAN Multiplayer for up to 3 players
//!
//! Uses laminar for reliable UDP transport.
//! Host-authority model: one player hosts, others connect.

use std::net::SocketAddr;
use std::time::Instant;
use laminar::{Packet, Socket, SocketEvent};
use serde::{Serialize, Deserialize};
use glam::Vec3;

use super::character::CharacterType;
use super::entity::Team;

/// Default port for game server
pub const DEFAULT_PORT: u16 = 7878;

/// Maximum players (including host)
pub const MAX_PLAYERS: usize = 3;

/// Player ID (0 = host, 1-2 = clients)
pub type PlayerId = u8;

//=============================================================================
// NETWORK MESSAGES
//=============================================================================

/// Messages sent from client to host
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClientMessage {
    /// Request to join the game
    Join {
        name: String,
        character: CharacterType,
        team: Team,
    },
    /// Player input each frame
    Input(PlayerInput),
    /// Graceful disconnect
    Disconnect,
    /// Ping for latency measurement
    Ping(u64),
}

/// Messages sent from host to clients
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServerMessage {
    /// Welcome message with assigned player ID
    Welcome {
        player_id: PlayerId,
        player_count: u8,
    },
    /// Another player joined
    PlayerJoined {
        player_id: PlayerId,
        name: String,
        character: CharacterType,
        team: Team,
    },
    /// Full game state snapshot
    GameState(NetworkGameState),
    /// Player left the game
    PlayerLeft {
        player_id: PlayerId,
    },
    /// Pong response with server tick
    Pong {
        client_time: u64,
        server_tick: u64,
    },
}

/// Player input sent each frame
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlayerInput {
    /// Movement direction (normalized or zero)
    pub move_x: f32,
    pub move_z: f32,
    /// Aim direction (toward cursor)
    pub aim_x: f32,
    pub aim_z: f32,
    /// Ability buttons pressed this frame
    pub q_pressed: bool,
    pub w_pressed: bool,
    pub e_pressed: bool,
    pub r_pressed: bool,
    /// Character switch (1, 2, 3) or 0 for none
    pub character_switch: u8,
}

//=============================================================================
// NETWORK GAME STATE
//=============================================================================

/// Compressed player state for network sync
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkPlayer {
    pub id: PlayerId,
    pub position: [f32; 3],
    pub facing: [f32; 3],
    pub health: f32,
    pub max_health: f32,
    pub character: CharacterType,
    pub is_empowered: bool,  // For Mystic
}

/// Compressed minion state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkMinion {
    pub position: [f32; 3],
    pub health: f32,
    pub team: Team,
    pub minion_type: u8,  // 0=melee, 1=ranged, 2=siege
}

/// Compressed projectile state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkProjectile {
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub team: Team,
    pub width: f32,
}

/// Compressed capture point state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkCapturePoint {
    pub position: [f32; 2],
    pub progress: f32,
    pub state: u8,  // 0=neutral, 1=ally, 2=enemy, 3=contested
}

/// Full game state snapshot sent to clients
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkGameState {
    pub tick: u64,
    pub game_timer: f32,
    pub ally_score: f32,
    pub enemy_score: f32,
    pub players: Vec<NetworkPlayer>,
    pub minions: Vec<NetworkMinion>,
    pub projectiles: Vec<NetworkProjectile>,
    pub capture_points: Vec<NetworkCapturePoint>,
}

//=============================================================================
// NETWORK MANAGER
//=============================================================================

/// Connection state for a remote player
#[derive(Debug)]
pub struct RemotePlayer {
    pub id: PlayerId,
    pub addr: SocketAddr,
    pub name: String,
    pub character: CharacterType,
    pub team: Team,
    pub last_input: PlayerInput,
    pub last_seen: Instant,
}

/// Network mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkMode {
    /// Single player (no networking)
    Offline,
    /// Hosting a game
    Host,
    /// Connected to a host
    Client,
}

/// Manages network connections and message passing
pub struct NetworkManager {
    pub mode: NetworkMode,
    pub socket: Option<Socket>,
    pub local_player_id: PlayerId,
    
    // Host-specific
    pub remote_players: Vec<RemotePlayer>,
    pub next_player_id: PlayerId,
    
    // Client-specific
    pub host_addr: Option<SocketAddr>,
    
    // Stats
    pub tick: u64,
    pub last_state_time: Instant,
}

impl NetworkManager {
    /// Create offline (single-player) manager
    pub fn offline() -> Self {
        Self {
            mode: NetworkMode::Offline,
            socket: None,
            local_player_id: 0,
            remote_players: Vec::new(),
            next_player_id: 1,
            host_addr: None,
            tick: 0,
            last_state_time: Instant::now(),
        }
    }
    
    /// Start as host on given port
    pub fn start_host(port: u16) -> Result<Self, String> {
        let addr = format!("0.0.0.0:{}", port);
        let socket = Socket::bind(&addr)
            .map_err(|e| format!("Failed to bind to {}: {}", addr, e))?;
        
        log::info!("🌐 Hosting game on port {}", port);
        
        Ok(Self {
            mode: NetworkMode::Host,
            socket: Some(socket),
            local_player_id: 0,
            remote_players: Vec::new(),
            next_player_id: 1,
            host_addr: None,
            tick: 0,
            last_state_time: Instant::now(),
        })
    }
    
    /// Connect to host as client
    pub fn connect_client(host_addr: &str, name: String, character: CharacterType, team: Team) -> Result<Self, String> {
        // Bind to any available port
        let socket = Socket::bind("0.0.0.0:0")
            .map_err(|e| format!("Failed to bind socket: {}", e))?;
        
        let addr: SocketAddr = host_addr.parse()
            .map_err(|e| format!("Invalid address '{}': {}", host_addr, e))?;
        
        log::info!("🌐 Connecting to {}...", addr);
        
        let mut manager = Self {
            mode: NetworkMode::Client,
            socket: Some(socket),
            local_player_id: 255,  // Will be assigned by server
            remote_players: Vec::new(),
            next_player_id: 0,
            host_addr: Some(addr),
            tick: 0,
            last_state_time: Instant::now(),
        };
        
        // Send join request
        manager.send_to_host(&ClientMessage::Join { name, character, team })?;
        
        Ok(manager)
    }
    
    /// Send message to host (client only)
    pub fn send_to_host(&mut self, msg: &ClientMessage) -> Result<(), String> {
        let socket = self.socket.as_mut().ok_or("No socket")?;
        let addr = self.host_addr.ok_or("No host address")?;
        
        let data = bincode::serialize(msg)
            .map_err(|e| format!("Serialize error: {}", e))?;
        
        let packet = Packet::reliable_ordered(addr, data, Some(0));
        socket.send(packet).map_err(|e| format!("Send error: {}", e))?;
        
        Ok(())
    }
    
    /// Broadcast message to all clients (host only)
    pub fn broadcast(&mut self, msg: &ServerMessage) -> Result<(), String> {
        let socket = self.socket.as_mut().ok_or("No socket")?;
        
        let data = bincode::serialize(msg)
            .map_err(|e| format!("Serialize error: {}", e))?;
        
        for player in &self.remote_players {
            let packet = Packet::reliable_ordered(player.addr, data.clone(), Some(0));
            let _ = socket.send(packet);
        }
        
        Ok(())
    }
    
    /// Broadcast unreliable (for frequent state updates)
    pub fn broadcast_unreliable(&mut self, msg: &ServerMessage) -> Result<(), String> {
        let socket = self.socket.as_mut().ok_or("No socket")?;
        
        let data = bincode::serialize(msg)
            .map_err(|e| format!("Serialize error: {}", e))?;
        
        for player in &self.remote_players {
            let packet = Packet::unreliable(player.addr, data.clone());
            let _ = socket.send(packet);
        }
        
        Ok(())
    }
    
    /// Poll for incoming messages
    pub fn poll(&mut self) -> Vec<NetworkEvent> {
        let mut events = Vec::new();
        
        if let Some(socket) = &mut self.socket {
            socket.manual_poll(Instant::now());
            
            while let Some(event) = socket.recv() {
                match event {
                    SocketEvent::Packet(packet) => {
                        let addr = packet.addr();
                        let data = packet.payload();
                        
                        if self.mode == NetworkMode::Host {
                            // Parse as ClientMessage
                            if let Ok(msg) = bincode::deserialize::<ClientMessage>(data) {
                                events.push(NetworkEvent::ClientMessage(addr, msg));
                            }
                        } else {
                            // Parse as ServerMessage
                            if let Ok(msg) = bincode::deserialize::<ServerMessage>(data) {
                                events.push(NetworkEvent::ServerMessage(msg));
                            }
                        }
                    }
                    SocketEvent::Connect(addr) => {
                        log::info!("🔗 Connection from {}", addr);
                    }
                    SocketEvent::Disconnect(addr) => {
                        log::info!("🔌 Disconnected: {}", addr);
                        events.push(NetworkEvent::Disconnected(addr));
                    }
                    SocketEvent::Timeout(addr) => {
                        log::warn!("⏰ Timeout: {}", addr);
                        events.push(NetworkEvent::Disconnected(addr));
                    }
                }
            }
        }
        
        events
    }
    
    /// Handle a join request (host only)
    pub fn handle_join(&mut self, addr: SocketAddr, name: String, character: CharacterType, team: Team) -> Option<PlayerId> {
        if self.remote_players.len() >= MAX_PLAYERS - 1 {
            log::warn!("Game full, rejecting {}", addr);
            return None;
        }
        
        // Check if already connected
        if self.remote_players.iter().any(|p| p.addr == addr) {
            log::warn!("Already connected: {}", addr);
            return None;
        }
        
        let id = self.next_player_id;
        self.next_player_id += 1;
        
        self.remote_players.push(RemotePlayer {
            id,
            addr,
            name: name.clone(),
            character,
            team,
            last_input: PlayerInput::default(),
            last_seen: Instant::now(),
        });
        
        log::info!("👤 Player {} ({}) joined as Player {} on team {:?}", name, addr, id, team);
        
        Some(id)
    }
    
    /// Get player count including host
    pub fn player_count(&self) -> usize {
        1 + self.remote_players.len()
    }
    
    /// Check if game is active
    pub fn is_online(&self) -> bool {
        self.mode != NetworkMode::Offline
    }
}

/// Events from network polling
#[derive(Debug)]
pub enum NetworkEvent {
    ClientMessage(SocketAddr, ClientMessage),
    ServerMessage(ServerMessage),
    Disconnected(SocketAddr),
}
