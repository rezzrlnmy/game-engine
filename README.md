# Nodus Engine

Game engine 2D di Rust yang terinspirasi arsitektur Godot — SceneTree, Node, sinyal, dan fisika dasar — dengan renderer software (tanpa GPU) dan editor GUI ala Godot. Berjalan di Linux dan Windows.

> Status: aktif dikembangkan. Editor GUI sudah bisa dipakai (M3). Dukungan 3D sedang dikerjakan (M6).

## Fitur

- **SceneTree & Node**: arena `NodeId`, hierarki, `get_node("../Sibling")`, downcast `as_any`.
- **Lifecycle ala Godot**: `ready()`, `process(delta)`, `physics_process(delta)`, `draw(canvas)`, `input(event)`.
- **Node bawaan**:
  - `Node2D`: Transform2D (origin, rotation, scale) + transform global hierarki.
  - `Sprite2D`: rect berwarna atau tekstur PNG (`texture_path`).
  - `Camera2D`: smooth follow + zoom.
  - `CharacterBody2D`: `move_and_slide()`, `is_on_floor`.
  - `Area2D`: overlap diatur manual lewat `set_overlapping()` (deteksi otomatis direncanakan di M5).
  - `Timer`: `wait_time`, `one_shot`, `autostart`, sinyal `timeout`.
  - `Label`: font bitmap 8x8 bawaan, tanpa file font eksternal.
- **Sinyal**: bus pub-sub (`connect`, `emit`).
- **InputMap**: action mapping ala Godot (`is_action_pressed`, `get_axis`, `get_vector`).
- **Scene `.nodus`**: serialisasi JSON + refleksi properti (`ReflectNode` + registry) — scene bisa disimpan dan dibuka dari editor.
- **Renderer software**: Canvas CPU (rect, circle, line, text, texture blit dengan alpha blend). Tanpa GPU.
- **Backend**: window native via minifb (X11/Wayland), terminal ANSI 24-bit, headless (CI).

## Editor (`nodus-editor`)

Editor GUI (egui) dengan Hierarchy, Inspector, Asset Browser, Viewport, dan Play/Pause/Stop:

- tambah / duplikat / hapus node dari Hierarchy, edit properti real-time di Inspector
- gizmo translate di viewport (drag objek, panah X/Y untuk kunci sumbu)
- Save / Open scene `.nodus`

```bash
cargo run --release --bin nodus-editor
```

## Mulai cepat

Prasyarat: Rust stable (cargo).

```bash
git clone https://github.com/rezzylrn/game-engine
cd game-engine

cargo test                                  # 17 tes
cargo run --release                         # demo platformer (window)
cargo run --release -- --term               # demo di terminal ANSI
cargo run --release -- --headless --frames=300
cargo run --release --bin nodus-editor      # editor GUI
```

## Windows

Build Windows tersedia di [Releases](https://github.com/rezzylrn/game-engine/releases) (`nodus-editor.exe`, `nodus.exe`, sudah termasuk folder `assets/`). Cross-compile dari Linux (mingw). Demo teruji jalan di Wine; editor masih perlu QA di Windows beneran.

## Struktur proyek

```text
src/
  scene/          # SceneTree, Node trait, refleksi, registry, serializer .nodus
  nodes/          # Node2D, Sprite2D, Camera2D, CharacterBody2D, Area2D, Timer, Label
  render/         # Canvas software, tekstur PNG, window, terminal
  physics/        # Rect2, Shape2D, collision
  input/          # InputMap
  core/           # App loop, SignalBus, Time
  math/           # Vec2, Rect2, Transform2D
  bin/editor.rs   # editor GUI (egui)
crates/minifb/    # minifb 0.29 di-vendor + patch (keymap Wayland, XIM ibus)
examples/flappy_rust.rs
assets/           # player_icon.png
tests/engine_tests.rs
```

## Roadmap

- [x] M1 — Refleksi + serialisasi JSON + tekstur PNG
- [x] M2 — Editor shell (dock, viewport, Play/Stop)
- [x] M3 — Hierarchy interaktif + Inspector + gizmo + Save/Open
- [ ] M4 — Asset Browser drag-and-drop (berjalan)
- [ ] M5 — No-code Event-Action (WHEN → IF → DO) + deteksi tabrakan otomatis + runner `nodus run`
- [ ] M6 — Dukungan 3D (software rasterizer: depth buffer, proyeksi perspektif)

## Catatan

- Area2D saat ini pasif: overlap harus di-set manual oleh kode game; deteksi otomatis hadir di M5.
- Editor memaksa X11 saat Wayland dan X11 sama-sama tersedia (menghindari bug keymap Wayland).
