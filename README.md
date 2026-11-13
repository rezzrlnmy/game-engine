# Nodus Engine (Rust Godot-Architecture Native Linux)

Game engine native Linux terinspirasi arsitektur Godot (SceneTree, Node hierarchy, Signals, CharacterBody2D, InputMap).

## Fitur Godot di Rust
- **SceneTree & Node Hierarchy**: Arena berbasis `NodeId`, traversal urut pohon, downcast `as_any`, pencarian path node (`get_node("../Sibling")`).
- **Lifecycle Godot**: `ready()`, `process(delta)`, `physics_process(delta)`, `draw(canvas)`, `input(event)`.
- **Node Bawaan**:
  - `Node2D`: Transform2D (origin, rotation, scale), kalkulasi hierarki transform global.
  - `Sprite2D`: Gambar rect/tekstur warna, offset, centered, screen projection.
  - `Camera2D`: Viewport offset, zoom, smooth lerp tracking.
  - `CharacterBody2D`: Velocity, gravity, `move_and_slide()` resolusi tabrakan normal & kontak lantai (`is_on_floor`).
  - `Area2D`: Trigger overlap `Shape2D`, sinyal `body_entered` / `body_exited`.
  - `Timer`: `wait_time`, `one_shot`, `autostart`, sinyal `timeout`.
  - `Label`: Bitmap text rendering (font 8x8 bawaan tanpa perlu font file eksternal).
- **Signal Bus**: Observer pub-sub decoupled (`connect`, `emit`, `SignalArg`).
- **InputMap**: Godot-like action mapping (`is_action_pressed`, `get_axis`, `get_vector`).
- **Rendering Backends**:
  - Native Linux Window: `minifb` (X11 & Wayland).
  - Terminal: ANSI 24-bit RGB half-block (`▀`) 60 FPS langsung di shell/SSH.
  - Headless: Mode server / automated CI test.

## Build & Run

```bash
cd /root/workspace/nodus-engine

# Jalankan test suite (6 tests: physics, tree, signal, math, transform, lifecycle)
cargo test

# Jalankan demo windowed (X11 / Wayland)
cargo run --release

# Jalankan demo di terminal ANSI (cocok buat SSH / headless VM)
cargo run --release -- --term

# Jalankan benchmark headless (misal 300 frame)
cargo run --release -- --headless --frames=300
```
