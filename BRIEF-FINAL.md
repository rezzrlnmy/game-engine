# BRIEF FINAL — Nodus Engine → GUI Editor (sintesis 3 review, 2026-11-13)

Sumber: REVIEW-RLNMY.md (tes langsung di VM) + REVIEW-GEMINI.md (Hydrogen fallback, BUKAN Argon High) + REVIEW-HERMES.md (author engine). Konsensus 3/3 kecuali dinyatakan lain.

## Tujuan akhir
User bisa bikin game 2D lengkap hanya dari tampilan GUI, tanpa tulis kode: scene tree visual, drag-and-drop aset di viewport, inspector properti, asset browser + import PNG, tombol Play/Stop, dan cara "program" tanpa ngoding.

## Fakta terverifikasi
- `cargo test` 6/6 lolos; demo headless 300 frame jalan (exit 0). Mode window BELUM dites (VM headless).
- Engine Rust ~2000 LOC: SceneTree arena (HashMap<NodeId, NodeEntry>), trait Node, SignalBus, InputMap, CharacterBody2D + move_and_slide, Area2D, Timer, Label bitmap 8x8.
- TIDAK ADA: serde, format save/load scene, refleksi properti, asset pipeline (Sprite2D = rect warna), pemisahan mode Editor vs Runtime, clipping/scissor di Canvas, texture blit alpha.
- Fondasi yang sudah ada: mouse position + button di InputMap, `screen_to_world`/`world_to_screen` di Canvas, fixed timestep physics 60 Hz vs process variabel.
- NodeId counter u64 monoton naik, TIDAK pernah dipakai ulang — risiko stale-id karena reuse TIDAK ada; masalah nyata = referensi menggantung + tidak ada validasi id.
- **Temuan Hermes (author):** Area2D PASIF — tidak ada collision world/broadphase, overlap harus di-set manual (`set_overlapping`) dari script luar; CharacterBody2D butuh array obstacles manual + gravitasi dihitung manual di PlayerController; minifb TIDAK punya event drag-and-drop OS, scroll wheel, atau text input/IME.

## Keputusan arsitektur (final)
| Keputusan | Final | Alasan / suara |
|---|---|---|
| UI toolkit | **eframe/egui (backend glow)** | 3/3 sepakat. Immediate-mode cocok dengan game loop; widget editor sudah ada; Canvas lama di-upload sebagai `egui::ColorImage` texture viewport. DITOLAK: widget custom di Canvas (jebakan ribuan baris), iced (Elm terlalu kaku), winit/wgpu polos (boilerplate GPU). |
| Format scene | **JSON, ekstensi `.nodus`** | Hermes + rlnmy. Gemini usul RON — ditolak: JSON lebih dikenal, `serde_json::Value` tampung properti dinamis, diff-friendly di Git. |
| Refleksi properti | **Trait `ReflectNode` + `NodeRegistry` (factory)** | Desain Hermes (paling konkret): `PropType`/`PropValue` enum (Float, Int, String, Bool, Vec2, Color, Shape), `get_properties`/`set_property`, registry `HashMap<String, NodeConstructor>`. |
| No-code | **Event-Action Table / TCA** (WHEN trigger → IF condition → DO action) | 3/3 sepakat. DITOLAK: visual scripting node-graph (Godot 4 sendiri menghapus VisualScript; 3000+ LOC sendiri) dan behavior-block Scratch (layout nesting rumit di immediate-mode UI). Dieksekusi node universal `BehaviorNode`/`Scriptable2D` di `physics_process`/`input`. |
| Asset pipeline | **crate `image` (PNG only) + struct `Texture` + `Canvas::draw_texture` (alpha blend)** | Hermes. Sprite2D tambah field `texture_path: Option<String>`. Audio (`rodio`) DITUNDA sampai gameplay audio. |
| Play/Stop | **Snapshot JSON in-memory**: Play → serialize scene ke String JSON; Stop → deserialize kembali | 3/3 sepakat. Nol kebocoran state. |
| Struktur binary | **Core `nodus_engine` tetap bebas GUI; binary editor terpisah `nodus-editor`** | Hermes (risiko display server): CI + headless tetap jalan tanpa display. Editor probe display, kalau tidak ada beri panduan `xvfb-run`. |

## Milestone (urutan mengikat, review per milestone)
### M0 — Regression gate + putuskan stack (SELESAI via brief ini)
Gate: `cargo test` 6/6 + headless 300 frame hijau. Stack diputuskan di tabel atas.

### M1 — Fondasi Refleksi, Serialisasi JSON & Texture Pipeline
- `ReflectNode` + daftarkan semua node bawaan (Node2D, Sprite2D, Camera2D, Area2D, CharacterBody2D, Label, Timer) ke `NodeRegistry`.
- `SceneSerializer::save_to_string` / `load_from_string` (JSON `.nodus`).
- Crate `image` PNG-only, struct `Texture { width, height, pixels: Vec<u32> }`, `Canvas::draw_texture` dengan alpha blending. Sprite2D dukung `texture_path`.
- **Pre-validasi Play/Stop (risiko Hermes #2):** unit test serialize SceneTree ke JSON in-memory → simulasi physics 300 frame + hapus node → restore dari JSON → assert semua properti + struktur tree identik dengan baseline.
- **Acceptance:** `test_scene_serialization_roundtrip` (hierarki Sprite2D+Camera2D+Area2D, field identik setelah round-trip); `test_texture_loading_and_blitting` (PNG 16x16, pixel buffer sesuai alpha-blend); 6 test lama tetap hijau; headless tetap jalan.

### M2 — App Shell Editor & Viewport Interaktif
- Binary `nodus-editor`; layout dock: Hierarchy (kiri), Inspector (kanan), Asset Browser (bawah), Viewport (tengah), Toolbar (atas).
- Canvas Nodus sebagai tekstur interaktif 60 FPS di central panel; editor camera pan (klik tengah) + zoom (mouse wheel) independen dari kamera gameplay.
- Toolbar Play/Pause/Stop + snapshot isolation (M1).
- Resolusi render software internal dipertahankan rendah (320x240 atau 640x360), texture filter nearest-neighbor (cegah overhead copy buffer, risiko Hermes #4).
- **Acceptance:** window GUI lengkap muncul; pan/zoom editor tidak memengaruhi kamera gameplay; Play lalu Stop mengembalikan posisi + status objek persis.

### M3 — Manipulasi Scene Visual, Hierarchy & Inspector Real-Time
- Hierarchy: klik seleksi, klik kanan Add Node, Delete/Duplicate. Inspector: semua properti via `ReflectNode`, edit real-time. Viewport gizmo: klik objek (point-in-rect), drag handle untuk geser. Save/Open `.nodus` dari file picker GUI.
- **Fase peminjaman tegas (risiko Hermes #3):** fase Engine Step dan fase Editor UI Update tidak boleh tumpang-tindih meminjam node yang sama (`Rc<RefCell>` → `BorrowMutError` = panic).
- **Acceptance:** scene dibuat murni dari GUI (Add Sprite2D → drag di viewport → ubah warna/ukuran di Inspector → save `level.nodus` → buka lagi, susunan persis sama).

### M4 — Asset Browser & Import Pipeline Drag-and-Drop
- Panel Asset Browser navigasi folder `assets/`; drag PNG dari Asset Browser ke Viewport → Sprite2D bertekstur di koordinat cursor; drag PNG ke slot `texture` di Inspector Sprite2D.
- **Acceptance:** taruh PNG di `assets/` → muncul di Asset Browser; drag ke Viewport → sprite bertekstur terlihat + tersimpan di JSON.

### M5 — Event-Action No-Code Engine & Playable Game
- Node universal `BehaviorNode`; editor Event-Action di Inspector ("+ Add Event Rule": Trigger OnInput/OnCollision/EveryFrame/OnTimer → Condition → Action SetVelocity/AddForce/Destroy/PlayAnimation/RestartGame).
- **Broadphase collision detection otomatis di SceneTree** (wajib — Area2D saat ini pasif, trigger collision tidak akan jalan tanpa ini).
- Satu game demo 2D lengkap (Flappy Bird atau Platformer) **100% dari GUI editor**, simpan `flappy_nocode.nodus`. CLI runner `nodus run <file.nodus>` (standalone window/terminal/headless).
- **Acceptance:** game bisa dimainkan penuh (gerak, lompat, gravitasi, collision obstacle, kalah/reset, skor) dari editor; jalan di dalam editor (Play) maupun runner standalone.

## Aturan keras eksekusi
- JANGAN rusak: 6 unit test, mode headless + terminal ANSI, demo `main.rs`, `examples/flappy_rust.rs`.
- Dilarang widget UI custom di atas Canvas — pakai widget egui standar sampai M4 selesai (cegah second-system effect: 2.000 → 15.000+ baris).
- Dilarang klaim "final/perfect" sebelum diuji end-to-end dari GUI yang sesungguhnya.
- Validasi NodeId saat load/undo; snapshot penuh saat Play.
- Setiap milestone: kerjakan → tes hijau → commit → BERHENTI, tunggu review rlnmy sebelum milestone berikutnya. Satu milestone per giliran, tidak boleh ngebut lompat milestone.
- Kualitas no-AI-slop: nama jelas, tidak ada placeholder/TODO, tidak ada code mati, setiap klaim di README harus sesuai code (pelajaran dari klaim Sprite2D/Area2D yang bohong).

## Risiko terbesar
1. Display server Linux headless (editor crash tanpa $DISPLAY) — mitigasi: binary terpisah + probe display.
2. State desynchronization Play/Stop (state hantu: sinyal, timer, velocity) — mitigasi: pre-validasi test M1.
3. Borrow conflict `Rc<RefCell<dyn Node>>` — mitigasi: pemisahan fase Engine vs Editor UI.
4. Overhead copy buffer Canvas → tekstur egui — mitigasi: resolusi internal rendah + nearest-neighbor.
5. Second-system effect (editor membengkak) — mitigasi: widget standar, tunda polish UI.
