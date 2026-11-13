# Review Arsitektur & Roadmap Nodus Engine -> GUI Editor

Review teknis menyeluruh oleh Hermes untuk transformasi Nodus Engine dari engine software-render ~2000 LOC menjadi visual 2D game editor ala Godot (no-code capable).

---

## 1. Penilaian Jujur Codebase Saat Ini

### A. Komponen yang Solid
1. **SceneTree & Arena NodeId** (`src/scene/tree.rs`):
   - Penyimpanan berbasis `HashMap<NodeId, NodeEntry>` terbukti stabil dan bebas cyclic reference borrow issue berkat pemisahan ID dan data node.
   - Hierarki transform (`local_transform` -> `global_transform`) bekerja akurat dengan propagasi rekursif parent-child.
   - Resolusi path node (`NodePath`: `..`, `Sibling`, `/root/Player`) intuitif dan lulus pengujian.
2. **Lifecycle Loop** (`src/core/app.rs`):
   - Pemisahan fixed timestep physics (60 Hz accumulator) vs frame process variabel vs draw call sudah mengikuti pola standar Godot.
   - Transisi status node (`ready` sekali jalan, `process`, `physics_process`, `draw`, `input`) terorganisir rapi.
3. **SignalBus** (`src/core/signal.rs`):
   - Implementasi decoupled observer pub-sub (`connect`, `emit`, `emit_deferred`) bekerja andal.
4. **InputMap** (`src/input/mod.rs`):
   - Abstraksi action name (`is_action_pressed`, `get_axis`, `get_vector`) bersih dan siap pakai untuk kontrol gameplay.
5. **Unit Tests**:
   - 6 test bawaan (`tests/engine_tests.rs`) lulus 100% (matematika Vec2, overlap Rect2, transform hierarchy, path resolution, lifecycle/signals, CharacterBody2D sliding).

---

### B. Komponen yang Rapuh & Klaim Berlebihan (README vs Fakta Code)
1. **Sprite2D Tanpa Tekstur (Bohong)**:
   - README mengklaim: *"Gambar rect/tekstur warna, offset, centered, screen projection"*.
   - Fakta di code (`src/nodes/sprite2d.rs`): Sprite2D **hanya menggambar kotak warna solid** via `canvas.draw_rect`. Belum ada kode tekstur, UV coordinates, sprite sheet, atau pemuatan image format apapun (PNG/JPG).
2. **Area2D Pasif Tanpa Deteksi Overlap Otomatis (Bohong)**:
   - README mengklaim: *"Area2D: Trigger overlap Shape2D, sinyal body_entered / body_exited"*.
   - Fakta di code (`src/nodes/area2d.rs`): Area2D **tidak mendeteksi overlap otomatis**. Engine tidak memiliki collision world / broadphase. Pada demo (`main.rs`), developer harus menghitung jarak secara manual lalu memanggil `area.set_overlapping(ctx, target_id, is_colliding)`. Jika tidak dipanggil manual dari script luar, Area2D diam membisu.
3. **CharacterBody2D Bergantung Obstacles Eksternal (Rapuh)**:
   - `move_and_slide(&mut self, ctx, obstacles: &[(Vec2, Shape2D)])` mewajibkan array rintangan dioper manual dari script luar. Body tidak bisa melakukan query otomatis ke scene tree untuk mencari objek collidable.
   - Gravitasi tidak ada di dalam CharacterBody2D; gravitasi dihitung manual di script luar (`PlayerController`).
4. **Backend minifb Terbatas (Rapuh untuk Editor GUI)**:
   - `minifb` hanya framebuffer blitter mentah.
   - Tidak ada event OS drag-and-drop file (kritis untuk drag asset PNG ke scene).
   - Tidak ada event mouse scroll wheel di abstraction `InputMap`.
   - Tidak ada penanganan text input / IME / unicode character events (kritis untuk input box text / nama node).

---

### C. Lubang Terbesar untuk Target GUI Editor
1. **Nol Serialisasi & Refleksi**:
   - `dyn Node` tidak mengimplementasikan `serde::Serialize` / `Deserialize`.
   - Tidak ada sistem RTTI / property reflection. Editor tidak bisa membaca properti node secara dinamis untuk ditampilkan di panel Inspector, dan tidak bisa menyimpan scene ke disk (`.nodus` / JSON).
2. **Nol Dynamic Scripting / Logic Engine**:
   - Seluruh logika objek saat ini adalah kode Rust yang dikompilasi statis (`impl Node for PlayerController`). Pengguna GUI non-coder tidak mungkin mengompilasi Rust tiap kali ingin mengatur aksi objek.
3. **Canvas Software Renderer Tanpa Clipping & Texture Blit**:
   - `Canvas` menggambar langsung ke buffer `Vec<u32>` via `set_pixel`.
   - Tidak ada fitur scissor rect / clipping (wajib untuk scrolling panel dan dock UI).
   - Tidak ada fungsi blit tekstur ber-alpha channel.
4. **Tidak Ada Isolasi State Antara Mode Edit dan Mode Play**:
   - Menjalankan game langsung memutasi objek di SceneTree (`queue_free`, perpindahan posisi, penambahan skor). Tanpa serialisasi snapshot (save state in-memory), menekan tombol "Stop" akan merusak scene yang sedang diedit.

---

## 2. Keputusan Arsitektur

### (a) UI Toolkit: egui vs iced vs Custom di Canvas/minifb vs winit/wgpu
* **Opsi 1 (Custom Widget di atas Canvas/minifb)**: Jebakan fatal. Membuat docking system, tree view hirarkis, inspector field, number scroller, color picker, dan modal dialog dari nol di atas font bitmap 8x8 akan menghabiskan ribuan baris kode rapuh dan performa lambat.
* **Opsi 2 (iced)**: Terlalu kaku. Arsitektur Elm (reaktif murni/asinkron) mempersulit manipulasi state in-place yang esensial pada game engine editor.
* **Opsi 3 (winit + wgpu)**: Terlalu berat. Membutuhkan ribuan baris boilerplate pipeline grafis GPU dan membatasi portabilitas di mesin Linux headless/VPS tanpa hardware Vulkan/GPU modern.
* **REKOMENDASI: `egui` (via `eframe` dengan backend `glow`)**:
  - **Alasan**:
    1. *Immediate Mode UI*: Paradigma paling natural untuk tooling game engine. Membuat Inspector dinamis dari reflection trait hanya butuh beberapa baris (`ui.add(DragValue)`, `ui.color_edit_button_srgba`).
    2. *Sangat Cepat Dikompilasi & Ringan*: Binary ramping, tidak membebani compile time.
    3. *Backend OpenGL/GLES (`glow`)*: Berjalan di seluruh distribusi Linux (X11, Wayland, dan software fallback Mesa `llvmpipe` jika di VPS).
    4. *Integrasi Viewport Mulus*: Engine Nodus tetap merender game software ke `Canvas.buffer` (`Vec<u32>`), lalu dioper ke `egui::ColorImage` dan ditampilkan di central panel `egui` via tekstur. Editor mengontrol pan/zoom dan manipulasi mouse secara independen.

---

### (b) Format Scene Save/Load & Refleksi Properti
* **Format File: JSON (`serde_json`)**:
  - Format terbuka, human-readable, mudah di-diff dengan Git, dan `serde_json::Value` memungkinkan penyimpanan properti dinamis tanpa skema statis yang kaku.
* **Mekanisme Refleksi & Registry**:
  1. **Trait `ReflectNode`** (atau integrasi langsung ke `Node`):
     ```rust
     pub enum PropType { Float, Int, String, Bool, Vec2, Color, Shape }
     pub enum PropValue {
         Float(f32), Int(i64), String(String), Bool(bool),
         Vec2(Vec2), Color(Color), Shape(Shape2D),
     }

     pub trait ReflectNode {
         fn class_name(&self) -> &str;
         fn get_properties(&self) -> Vec<(&'static str, PropType, PropValue)>;
         fn set_property(&mut self, name: &str, value: PropValue) -> Result<(), String>;
     }
     ```
  2. **NodeRegistry (Factory Pattern)**:
     - Registry singleton / konteks untuk mendaftarkan konstruktor node:
     ```rust
     pub type NodeConstructor = fn(name: &str) -> Box<dyn Node>;
     pub struct NodeRegistry {
         factories: HashMap<String, NodeConstructor>,
     }
     ```
  3. **Struktur JSON Scene (`.nodus`)**:
     Menyimpan array node datar dengan referensi `id` & `parent_id`, memuat data transform (`pos`, `rot`, `scale`, `z_index`), daftar properti custom, serta rule behavior no-code.

---

### (c) Asset Pipeline
* **Pemuatan Gambar**:
  - Crate: `image = { version = "0.25", default-features = false, features = ["png"] }`.
  - Struktur Tekstur internal:
    ```rust
    pub struct Texture {
        pub width: usize,
        pub height: usize,
        pub pixels: Vec<u32>, // 0xAARRGGBB
    }
    ```
  - Penambahan di `Canvas`: implementasi fungsi `draw_texture(&mut self, texture: &Texture, dest: Rect2, src: Option<Rect2>, tint: Color)` dengan alpha blending per pixel.
  - Update `Sprite2D`: field `pub texture_path: Option<String>` dan runtime texture lookup.
* **Audio Pipeline**:
  - Crate: `rodio` (ringan, cross-platform ALSA/PulseAudio/PipeWire untuk Linux). Ditunda hingga milestone audio gameplay.

---

### (d) Sistem No-Code: Event-Action Table (TCA)
* **Mengapa Menolak Visual Scripting Node Graph?**:
  - Godot 4 sendiri resmi menghapus VisualScript karena terlalu kompleks di-maintain, lambat dieksekusi, dan membingungkan pengguna pemula (spaghetti wires). Di engine berukuran 2000 LOC, membuat node graph renderer + execution VM akan menelan 3000+ LOC sendiri.
* **Mengapa Menolak Behavior Blocks (Scratch)?**:
  - Layout nesting blok visual memakan ruang layar dan rumit diimplementasikan pada immediate mode UI.
* **REKOMENDASI: Event-Action Table (Trigger-Condition-Action / TCA)** ala Construct 3 / Clickteam Fusion:
  - **Alasan**:
    1. *Struktur Data Linear & Bersih*:
       ```rust
       pub struct EventRule {
           pub trigger: Trigger,       // OnInput("ui_up"), OnCollision("Coin"), OnTimer(1.0), OnStart, EveryFrame
           pub conditions: Vec<Condition>, // PropertyCompare("health", Greater, 0), IsOnFloor
           pub actions: Vec<Action>,   // SetVelocityY(-300.0), AddScore(10), DestroySelf, RestartScene, SpawnNode("Bullet")
       }
       ```
    2. *Eksekusi Cepat & Mudah di-Debug*: Dieksekusi berurutan dalam `physics_process` atau `input` oleh satu node universal: `BehaviorNode` / `Scriptable2D`.
    3. *UI Bersih di Inspector*: Tampilan list rule dengan tombol dropdown sederhana: "WHEN [Trigger] IF [Condition] DO [Action]".
    4. *100% Serialisasi JSON*: Tidak ada pointer/grafik wire, murni array rule yang langsung tersimpan di file scene.

---

## 3. Rencana Milestone Berurutan (M1..M5)

### Komitmen: Apa yang HARUS TIDAK Rusak
- 6 unit test bawaan (`cargo test`) wajib terus lulus (`ok. 6 passed`).
- Mode headless (`--headless`) dan terminal ANSI (`--term`) tetap berfungsi untuk server/CI/testing.
- Demo platformer (`src/main.rs`) dan `examples/flappy_rust.rs` tetap bisa dikompilasi dan dimainkan.

---

### Milestone 1 (M1): Fondasi Refleksi, Serialisasi JSON & Texture Pipeline
* **Cakupan**:
  - Definisikan `ReflectNode` dan daftarkan semua node bawaan (`Node2D`, `Sprite2D`, `Camera2D`, `Area2D`, `CharacterBody2D`, `Label`, `Timer`) ke `NodeRegistry`.
  - Buat parser/serializer scene JSON (`SceneSerializer::save_to_string` dan `load_from_string`).
  - Tambahkan crate `image` (PNG only), struct `Texture`, dan fungsi `Canvas::draw_texture`.
  - Update `Sprite2D` agar mendukung file tekstur PNG.
* **Acceptance Criteria**:
  - Unit test `test_scene_serialization_roundtrip`: Sebuah scene dengan hierarki lengkap (Sprite2D, Camera2D, Area2D) disimpan ke JSON, di-load ulang, dan semua nilai field identik.
  - Unit test `test_texture_loading_and_blitting`: Memuat sample PNG 16x16 ke `Texture`, melakukan render via `Canvas::draw_texture`, dan memverifikasi buffer pixel sesuai alpha-blend.
  - 6 unit test lama tetap hijau (`cargo test`).

---

### Milestone 2 (M2): App Shell Editor & Viewport Interaktif (`eframe` + `egui`)
* **Cakupan**:
  - Buat binary baru `nodus-editor` (`src/bin/editor.rs` atau via feature `editor`).
  - Set up layout dock: Hierarchy (kiri), Inspector (kanan), Asset Browser (bawah), Viewport (tengah), Toolbar (atas).
  - Tampilkan software `Canvas` Nodus di central panel `egui` sebagai tekstur interaktif 60 FPS.
  - Tambahkan editor camera controls (klik tengah/pan, mouse wheel/zoom).
  - Tambahkan tombol toolbar: Play, Pause, Stop.
  - Implementasikan snapshot isolation: menekan "Play" membuat snapshot memori JSON; menekan "Stop" me-restore scene ke kondisi sebelum dimainkan.
* **Acceptance Criteria**:
  - `cargo run --bin nodus-editor` memunculkan window GUI lengkap dengan viewport game yang berjalan smooth.
  - Kamera editor dapat digeser (pan) dan dizoom tanpa memengaruhi kamera gameplay.
  - Play/Stop toggle bekerja: objek yang berpindah atau dihapus saat Play kembali ke posisi dan status semula saat ditekan Stop.

---

### Milestone 3 (M3): Manipulasi Scene Visual, Hierarchy & Inspector Real-Time
* **Cakupan**:
  - Panel Hierarchy: Menampilkan tree node interaktif, mendukung klik untuk seleksi, klik kanan untuk Add Node (Node2D, Sprite2D, dsb.), dan Delete/Duplicate.
  - Panel Inspector: Menampilkan semua properti node terpilih via `ReflectNode`, mendukung edit real-time (posisi, ukuran, warna, dsb.).
  - Viewport Gizmo: Klik objek di viewport untuk memilih (`raycast / point-in-rect`), drag handle panah/box untuk memindahkan posisi objek langsung dengan mouse.
  - File Operation: Tombol Save Scene (`.nodus`) dan Open Scene dari file picker GUI.
* **Acceptance Criteria**:
  - Pengguna dapat membuat scene dari GUI: klik "+ Add Sprite2D", drag posisi di viewport menggunakan mouse, ubah warna dan ukuran di Inspector, lalu simpan ke `level.nodus`.
  - File `level.nodus` dapat dibuka kembali di editor dengan susunan yang persis sama.

---

### Milestone 4 (M4): Asset Browser & Import Pipeline Drag-and-Drop
* **Cakupan**:
  - Panel Asset Browser: Navigasi folder `assets/`, menampilkan file PNG, scene file, dan metadata.
  - Drag-and-drop: Drag file PNG dari Asset Browser langsung ke dalam Viewport secara otomatis membuat node `Sprite2D` bertekstur di koordinat cursor drop.
  - Drag file PNG ke slot `texture` pada Inspector `Sprite2D`.
* **Acceptance Criteria**:
  - Menaruh file gambar PNG di folder `assets/` langsung memunculkan asset di panel Asset Browser.
  - Melakukan drag asset PNG ke Viewport menghasilkan sprite bertekstur yang langsung terlihat di canvas dan tersimpan di JSON.

---

### Milestone 5 (M5): Event-Action No-Code Engine & Playable Game
* **Cakupan**:
  - Buat node universal `BehaviorNode` (atau komponen behavior pada `Node2D`).
  - Panel Inspector dilengkapi editor Event-Action: "+ Add Event Rule", pemilihan Trigger (`OnInput`, `OnCollision`, `EveryFrame`, `OnTimer`), pemilihan Condition, dan penambahan Action (`SetVelocity`, `AddForce`, `Destroy`, `PlayAnimation`, `RestartGame`).
  - Broadphase collision detection otomatis di dalam SceneTree agar trigger collision berjalan tanpa perlu passing array manual.
  - Buat satu game demo 2D lengkap (misal Flappy Bird atau Platformer) **100% dari GUI editor** tanpa menulis kode Rust tambahan, lalu simpan ke `flappy_nocode.nodus`.
  - CLI Runner: `nodus run flappy_nocode.nodus` untuk menjalankan game hasil editor di mode standalone window/terminal/headless.
* **Acceptance Criteria**:
  - Game 2D dapat dimainkan penuh (input gerak, lompat, gravitasi, collision obstacle, kalah/reset, skor) yang dibuat murni dari editor GUI.
  - Game dapat dijalankan baik di dalam editor (tombol Play) maupun via binary runner standalone.

---

## 4. Risiko Terbesar & Validasi Pre-Implementation

### Risiko 1: Masalah Display Server Linux (Headless / Wayland / X11)
* **Deskripsi**: Di lingkungan server Linux atau container tanpa active display (`$DISPLAY` / `WAYLAND_DISPLAY` kosong), inisialisasi windowing GUI (`eframe` / `winit`) akan crash/panic seketika.
* **Yang Harus Divalidasi Dulu**:
  - Pisahkan core engine (`nodus_engine`) dan editor binary (`nodus-editor`). Core engine harus tetap 100% bebas dependensi GUI framework sehingga test CI dan mode headless tetap berjalan lancar tanpa display server.
  - Lakukan probe deteksi display pada binary editor; jika display tidak ditemukan, tampilkan panduan jelas (misal kebutuhan `xvfb-run` atau virtual desktop).

### Risiko 2: State Desynchronization pada Siklus Play/Stop
* **Deskripsi**: Jika snapshot scene tidak meng-capture 100% state internal (misal state sinyal, timer, atau physics velocity), menekan Play lalu Stop akan meninggalkan "state hantu" yang merusak scene editor.
* **Yang Harus Divalidasi Dulu**:
  - Tulis unit test khusus sebelum membuat GUI: serialisasi SceneTree ke string JSON in-memory -> jalankan simulasi physics 300 frame dengan pergerakan acak dan penghapusan node -> restore SceneTree dari JSON -> assert semua properti dan struktur tree kembali identik dengan baseline.

### Risiko 3: Borrow Conflict pada `Rc<RefCell<dyn Node>>`
* **Deskripsi**: Engine saat ini menggunakan `Rc<RefCell<dyn Node>>`. Jika Inspector GUI meminjam node secara mutable (`borrow_mut()`) pada saat traversal engine sedang berlangsung, aplikasi akan panic seketika (`BorrowMutError`).
* **Yang Harus Divalidasi Dulu**:
  - Pisahkan fase dengan tegas: fase Engine Step (update/draw) dan fase Editor UI Update tidak boleh tumpang-tindih meminjam node yang sama.

### Risiko 4: Overhead Memori & Copy Buffer Canvas ke GUI
* **Deskripsi**: Mengonversi dan menyalin buffer pixel software (`Canvas.buffer` `Vec<u32>`) ke tekstur `egui` di setiap frame pada resolusi tinggi berpotensi memicu latency memory copy CPU-ke-GPU.
* **Yang Harus Divalidasi Dulu**:
  - Ukuran render software internal dipertahankan pada resolusi game asli (misal 320x240 atau 640x360), lalu ditampilkan di panel egui menggunakan texture filter nearest-neighbor. Ini menghasilkan tampilan retro yang tajam dan beban salin buffer sangat minim (< 1 ms per frame).

---
*Dokumen ini adalah rencana arsitektur definitif sebelum implementasi kode editor dimulai.*
