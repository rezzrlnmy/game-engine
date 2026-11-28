# Nodus Engine

Game engine 2D & 3D di Rust yang terinspirasi arsitektur Godot — SceneTree, Node, sinyal, animasi skeletal 3D (bone + FK/IK), fisika 2D/3D + rigid body + character motor, tactical NPC AI, dan software rasterizer CPU (tanpa GPU) lengkap dengan editor GUI ala Godot. Berjalan di Linux dan Windows.

> Status: aktif dikembangkan. Mendukung penuh 3D articulated bone rigs (`Skeleton`, `HumanoidAnimator`), `RigidBody3D`, `CharacterMotor3D` (lari/jongkok/slide/mantle/wall-jump/fall damage/tactical roll), `NpcBrain` AI, serta water physics berbasis flag `--water` agar tetap ringan di CPU tanpa GPU.

## Fitur

- **SceneTree & Node**: arena `NodeId`, hierarki transform 2D & 3D, `get_node("../Sibling")`, downcast `as_any`.
- **Bone Rigging & Animasi Prosedural (`src/animation/`)**:
  - `Skeleton::humanoid()` 15-bone (Hips, Spine, Chest, Neck, Head, Shoulder/UpperArm/Forearm L&R, Thigh/Shin L&R) dengan Forward Kinematics (`compute_world_matrices`), analytical Law-of-Cosines 2-bone IK (`solve_two_bone_ik`), dan head look-at (`apply_look_at`).
  - `HumanoidAnimator` dengan cross-fade pose blending, spring landing squash & stretch, serta upper-body aiming/attack layering (`UpperBodyAction`), plus `draw_skeleton_debug` (`--bones` / `F4`).
- **Fisika 3D & Karakter Maksimal (`src/physics/`)**:
  - `RigidBody3D` + `step_rigid_bodies_3d`: kotak dinamis dengan massa, restitusi, friksi Coulomb, rotasi/torsi impak, tabrakan antar-benda (bisa ditumpuk & didorong), ledakan radial, dan auto-sleep.
  - `CharacterMotor3D`: step-up tangga halus, crouch dengan cek ketinggian atap (headroom check), slide saat sprint, wall-slide & wall-jump, double-jump, auto ledge-mantle, coyote time + jump buffer, serta perhitungan **fall damage bertingkat + Tactical Roll** (`Ctrl` sebelum mendarat untuk meredam damage jatuh).
  - **Simulasi Air 3D (`WaterVolume3D`, opt-in `--water` / `F3`)**: gaya apung Archimedes, redaman hidrodinamik, gelombang multi-oktaf, riak dinamis, berenang & menyelam. Dimatikan secara default agar performa CPU tanpa GPU tetap ringan.
- **Tactical NPC AI (`src/ai/`)**:
  - `NpcBrain` dengan sensor penglihatan (FOV cone + Line-of-Sight raycast + efek stealth saat jongkok), sensor pendengaran (`SoundEvent`), alert propagation antar-sekutu (`broadcast_alert`), whisker obstacle avoidance, deteksi jurang, dan Boids separation.
  - Role AI: `FriendlyScout` (sekutu aktif), `Striker` (melee flanker), `Sentinel` (ranged strafer), `Warden` (heavy ground-slam), dan `Boss` 2-fase.
- **Software Rasterizer 3D (CPU)**: depth buffer (`z` `[0..1]`), scratch buffer ter-reuse, 6-plane clip-space outcode culling, fast untextured solid path, convex scanline early-out, bilinear texturing, Fresnel & translucent pass, fog, serta grounded blob shadows.
- **Preset Resolusi**: `360p`, `450p` (`800x450`, default ringan untuk CPU), `540p`, `720p`, `900p`, hingga `1080p` (`1920x1080`).
- **Editor GUI (`nodus-editor`)**: Hierarchy dengan search filter, Inspector properti terefleksi, Gizmo 3D, viewport toggle `LINEAR`/`NEAREST`, Play/Pause/Stop snapshot, dan save/load `.nodus`.

## Game 3D: Chrono Citadel 3D (`nodus-3d`)

Demo action-adventure 3D dengan default **800x450** dan **Water OFF** (optimasi CPU tanpa VGA):
- Semua karakter memakai **15-bone rig** (Player, Kael Friendly Scout, Strikers, Sentinels, Gatekeeper Warden, dan Chrono Guardian Boss), termasuk ragdoll collapse saat kalah & NPC fall damage.
- Area Courtyard, West Rampart & Sky Bridge, **SE Parkour & Fall-Test Spire** (tangga step-up, crouch tunnel, wall-jump chute, deck jatuh tinggi), East Lava Chasm, serta Sunken Basin (air dapat diaktifkan kapan saja via `--water` atau tombol `F3`).
- Peti kayu berbasis `RigidBody3D` yang bisa didorong, ditembak berputar, atau terlempar oleh Chrono Pulse (`RMB`/`C`).

### Kontrol & Flag CLI
- **Gerakan**: `WASD` (gerak), `Shift` (sprint), `Ctrl` (jongkok / slide / **tactical roll sebelum mendarat** / menyelam), `Space` (lompat / 2x lompat / wall-jump / renang naik), `Q` (dash)
- **Aksi & Kamera**: `LMB`/`F`/`J` (Plasma Bolt), `RMB`/`C`/`K` (Chrono Pulse AoE), `E` (Bicara ke Kael / Quick Melee), `Mouse`/`Panah` (Putar kamera), `V` (1st/3rd person)
- **Sistem**: `Tab`/`Esc` (Menu Pengaturan), `F2` (Ganti Resolusi `1..6`), `F3` (Toggle Air ON/OFF), `F4` (Toggle Bone Debug ON/OFF)

```bash
cargo run --release --bin nodus-3d
cargo run --release --bin nodus-3d -- --bones                # Tampilkan skeleton bone 3D secara live
cargo run --release --bin nodus-3d -- --water --res=1280x720 # Aktifkan simulasi air di 720p
cargo run --release --bin nodus-3d -- --headless --frames=180
```

## Mulai cepat

Prasyarat: Rust stable (`cargo`).

```bash
git clone https://github.com/rezzrlnmy/game-engine
cd game-engine

cargo test --tests                     # Unit & integration tests (2D, 3D, Bone IK, RigidBody, Motor, AI, Editor)
cargo run --release --bin nodus-3d     # Game 3D Chrono Citadel
cargo run --release --bin nodus-editor # Editor GUI 2D/3D
cargo run --release                    # Demo 2D
```

## Struktur proyek

```text
src/
  animation/      # Skeleton 15-bone, FK/IK solver, HumanoidAnimator, debug draw
  ai/             # NpcBrain, perception (FOV/LOS/sound), obstacle/cliff avoidance, tactical combat
  physics/        # RigidBody3D, CharacterMotor3D, WaterVolume3D, 2D/3D collision & raycast
  render/         # Canvas & CPU 3D software rasterizer, Mesh3D + OBJ loader, Texture
  nodes/          # Node 2D & 3D (MeshInstance3D, Camera3D, Light3D, Water3D, CharacterBody3D, Collider3D)
  scene/          # SceneTree, Node trait, refleksi, registry, serializer .nodus
  bin/game_3d.rs  # Chrono Citadel 3D (nodus-3d)
  bin/editor.rs   # Editor GUI 2D/3D (nodus-editor)
tests/engine_tests.rs
```
