//! Dominion Engine - Custom MOBA Game Engine
//! 
//! A from-scratch game engine for Dominion-style capture point gameplay.
//!
//! ## Multiplayer Usage
//! - Single player: `cargo run`
//! - Host game: `cargo run -- --host`
//! - Host on custom port: `cargo run -- --host 8080`
//! - Join game: `cargo run -- --join 192.168.1.5:7878`
//! - Join with character: `cargo run -- --join 192.168.1.5 --char mystic`
//! - Join with team: `cargo run -- --join 192.168.1.5 --team enemy`

mod engine;

use engine::{App, network::{NetworkManager, DEFAULT_PORT}};
use engine::character::CharacterType;
use engine::entity::Team;
use std::env;

/// Network mode from command line
pub enum StartMode {
    Offline,
    Host(u16),
    Client { addr: String, character: CharacterType, team: Team },
}

fn parse_args() -> StartMode {
    let args: Vec<String> = env::args().collect();
    
    let mut host_port: Option<u16> = None;
    let mut join_addr: Option<String> = None;
    let mut character = CharacterType::Striker;
    let mut team = Team::Ally;
    
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--host" => {
                // Check for optional port
                let port = args.get(i + 1)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(DEFAULT_PORT);
                host_port = Some(port);
                if args.get(i + 1).and_then(|s| s.parse::<u16>().ok()).is_some() {
                    i += 1;
                }
            }
            "--join" => {
                if let Some(addr) = args.get(i + 1) {
                    // Add default port if not specified
                    let full_addr = if addr.contains(':') {
                        addr.clone()
                    } else {
                        format!("{}:{}", addr, DEFAULT_PORT)
                    };
                    join_addr = Some(full_addr);
                    i += 1;
                } else {
                    eprintln!("Error: --join requires an address (e.g., --join 192.168.1.5)");
                    std::process::exit(1);
                }
            }
            "--char" | "--character" => {
                if let Some(c) = args.get(i + 1) {
                    character = match c.to_lowercase().as_str() {
                        "striker" | "1" => CharacterType::Striker,
                        "titan" | "2" => CharacterType::Titan,
                        "mystic" | "3" => CharacterType::Mystic,
                        _ => {
                            eprintln!("Unknown character '{}'. Use: striker, titan, mystic", c);
                            std::process::exit(1);
                        }
                    };
                    i += 1;
                }
            }
            "--team" => {
                if let Some(t) = args.get(i + 1) {
                    team = match t.to_lowercase().as_str() {
                        "ally" | "blue" | "1" => Team::Ally,
                        "enemy" | "red" | "2" => Team::Enemy,
                        _ => {
                            eprintln!("Unknown team '{}'. Use: ally, enemy", t);
                            std::process::exit(1);
                        }
                    };
                    i += 1;
                }
            }
            "--help" | "-h" => {
                println!("Dominion Engine - Multiplayer MOBA");
                println!();
                println!("Usage:");
                println!("  cargo run                              Single player");
                println!("  cargo run -- --host                    Host game on port {}", DEFAULT_PORT);
                println!("  cargo run -- --host 8080               Host on custom port");
                println!("  cargo run -- --join <ip>               Join game at IP");
                println!();
                println!("Options:");
                println!("  --char <name>     Character: striker, titan, mystic");
                println!("  --team <team>     Team: ally (blue) or enemy (red)");
                println!();
                println!("Examples:");
                println!("  Player 1 (host): cargo run -- --host");
                println!("  Player 2 (ally): cargo run -- --join 192.168.1.5 --char titan");
                println!("  Player 3 (enemy): cargo run -- --join 192.168.1.5 --char mystic --team enemy");
                std::process::exit(0);
            }
            _ => {}
        }
        i += 1;
    }
    
    if let Some(port) = host_port {
        return StartMode::Host(port);
    }
    if let Some(addr) = join_addr {
        return StartMode::Client { addr, character, team };
    }
    
    StartMode::Offline
}

fn main() {
    // Initialize logging for wgpu debug output
    env_logger::init();
    
    let mode = parse_args();
    
    let network = match mode {
        StartMode::Offline => {
            log::info!("Starting Dominion Engine (Single Player)...");
            NetworkManager::offline()
        }
        StartMode::Host(port) => {
            log::info!("Starting Dominion Engine (Host on port {})...", port);
            match NetworkManager::start_host(port) {
                Ok(net) => net,
                Err(e) => {
                    eprintln!("Failed to start host: {}", e);
                    std::process::exit(1);
                }
            }
        }
        StartMode::Client { addr, character, team } => {
            log::info!("Starting Dominion Engine (Joining {} as {:?} on {:?})...", addr, character, team);
            match NetworkManager::connect_client(&addr, "Player".to_string(), character, team) {
                Ok(net) => net,
                Err(e) => {
                    eprintln!("Failed to connect: {}", e);
                    std::process::exit(1);
                }
            }
        }
    };
    
    // Create and run the application with network manager
    let app = App::new("Dominion Engine", 1280, 720);
    app.run_with_network(network);
}
