# Dominion Engine 🎮

A multiplayer MOBA-style game engine built from scratch in Rust with GPU rendering.

## Features

- 🎯 **Dominion-style gameplay** - Capture points, minion waves, abilities
- 🌐 **3-player LAN multiplayer** - Host/join with friends
- ⚔️ **3 playable characters** - Striker, Titan, Mystic
- 🔴🔵 **Team selection** - Play as Ally or Enemy

## Requirements

- [Rust](https://rustup.rs/) (latest stable)
- A GPU with Vulkan/Metal/DX12 support

## Installation

```bash
# Clone the repo
git clone https://github.com/YOUR_USERNAME/dominion-engine.git
cd dominion-engine

# Build and run
cargo run
```

## How to Play

### Single Player
```bash
cargo run
```

### Multiplayer (LAN or Hamachi)

**Player 1 (Host):**
```bash
cargo run -- --host
```

**Player 2 (Join as Titan):**
```bash
cargo run -- --join 192.168.1.5 --char titan
```

**Player 3 (Join as Enemy Mystic):**
```bash
cargo run -- --join 192.168.1.5 --char mystic --team enemy
```

### Over the Internet

1. All players install [Hamachi](https://vpn.net/) or [ZeroTier](https://zerotier.com/)
2. Create/join a virtual network
3. Use the virtual IP (e.g., `25.x.x.x` for Hamachi)

## Controls

| Key | Action |
|-----|--------|
| WASD | Move |
| Q | Primary ability |
| W | Secondary ability |
| E | Utility (Blink/Dash) |
| R | Ultimate |
| 1/2/3 | Switch character |

## Characters

| Character | Role | Abilities |
|-----------|------|-----------|
| **Striker** | ADC | Skillshots, Blink |
| **Titan** | Tank | Cone attack, Dash, Ground slam |
| **Mystic** | Support | Cone heal/damage, Tether, Shield, Empower |

## CLI Options

```
--host [port]      Host game (default: 7878)
--join <ip>        Join game at IP
--char <name>      Character: striker, titan, mystic
--team <team>      Team: ally (blue), enemy (red)
--help             Show help
```

## License

MIT License - do whatever you want with it!
# dominion-engine
