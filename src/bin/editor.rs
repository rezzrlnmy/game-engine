use eframe::egui::{self, Color32, StrokeKind, Vec2 as EguiVec2};
use nodus_engine::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayMode {
    Stopped,
    Playing,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolutionMode {
    Res320x240,
    Res640x360,
}

impl ResolutionMode {
    pub fn dimensions(&self) -> (usize, usize) {
        match self {
            ResolutionMode::Res320x240 => (320, 240),
            ResolutionMode::Res640x360 => (640, 360),
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            ResolutionMode::Res320x240 => "320 x 240",
            ResolutionMode::Res640x360 => "640 x 360",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GizmoDragMode {
    None,
    TranslateFree,
    TranslateX,
    TranslateY,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileDialogMode {
    None,
    Open,
    Save,
}

#[derive(Debug, Clone)]
pub enum HierarchyAction {
    Select(NodeId),
    AddSprite2D,
    AddNode(String),
    AddChild(NodeId, String),
    Delete(NodeId),
    Duplicate(NodeId),
}

pub struct AssetItem {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub size_bytes: u64,
}

pub struct EditorApp {
    // Engine State
    pub tree: SceneTree,
    pub canvas: Canvas,
    pub input: InputMap,
    pub time: Time,
    pub signals: SignalBus,
    pub registry: NodeRegistry,

    // Play/Pause/Stop & Snapshot Isolation
    pub play_mode: PlayMode,
    pub baseline_snapshot: Option<String>,

    // Editor Camera (independent from gameplay camera)
    pub editor_camera_offset: Vec2,
    pub editor_camera_zoom: f32,
    pub use_editor_camera: bool,

    // Rendering & Texture
    pub res_mode: ResolutionMode,
    pub rgba_scratch: Vec<u8>,
    pub viewport_texture: Option<egui::TextureHandle>,

    // Hierarchy & Selection
    pub selected_node: Option<NodeId>,
    pub node_counter: u64,

    // Gizmo Interaction
    pub gizmo_mode: GizmoDragMode,
    pub is_dragging_gizmo: bool,

    // File Operations & Dialog
    pub file_dialog_mode: FileDialogMode,
    pub file_dialog_path: String,
    pub current_scene_path: Option<String>,
    pub status_banner: Option<(String, Instant)>,

    // Asset Browser
    pub asset_dir: PathBuf,
    pub asset_files: Vec<AssetItem>,
    pub selected_asset: Option<PathBuf>,

    // Stats & Timing
    pub last_frame_instant: Instant,
    pub fps: f32,
    pub frame_count: u64,
    pub physics_accumulator: f32,

    // Headless / Automated test flag
    pub max_frames: Option<u64>,
}

impl EditorApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        max_frames: Option<u64>,
        scene_path: Option<&str>,
    ) -> Self {
        // Set dark theme style matching native Godot look
        cc.egui_ctx.set_visuals(egui::Visuals::dark());

        let res_mode = ResolutionMode::Res320x240;
        let (cw, ch) = res_mode.dimensions();
        let mut canvas = Canvas::new(cw, ch);
        canvas.clear(Color::DARK_GRAY);

        let asset_dir = PathBuf::from("assets");
        ensure_asset_dir(&asset_dir);

        let tree = if let Some(path) = scene_path {
            if let Ok(content) = fs::read_to_string(path) {
                SceneSerializer::load_from_string(&content)
                    .unwrap_or_else(|_| create_default_scene())
            } else {
                create_default_scene()
            }
        } else {
            create_default_scene()
        };

        let node_counter = tree.next_id();

        let mut app = Self {
            tree,
            canvas,
            input: InputMap::new(),
            time: Time::new(),
            signals: SignalBus::new(),
            registry: NodeRegistry::new(),

            play_mode: PlayMode::Stopped,
            baseline_snapshot: None,

            editor_camera_offset: Vec2::ZERO,
            editor_camera_zoom: 1.0,
            use_editor_camera: true,

            res_mode,
            rgba_scratch: vec![0u8; cw * ch * 4],
            viewport_texture: None,

            selected_node: None,
            node_counter,

            gizmo_mode: GizmoDragMode::None,
            is_dragging_gizmo: false,

            file_dialog_mode: FileDialogMode::None,
            file_dialog_path: "level.nodus".to_string(),
            current_scene_path: scene_path.map(|s| s.to_string()),
            status_banner: None,

            asset_dir: asset_dir.clone(),
            asset_files: Vec::new(),
            selected_asset: None,

            last_frame_instant: Instant::now(),
            fps: 60.0,
            frame_count: 0,
            physics_accumulator: 0.0,

            max_frames,
        };

        app.refresh_assets();
        app
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        let s = msg.into();
        self.status_banner = Some((s, Instant::now()));
    }

    pub fn refresh_assets(&mut self) {
        self.asset_files.clear();
        if let Ok(entries) = fs::read_dir(&self.asset_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let is_dir = path.is_dir();
                let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                self.asset_files.push(AssetItem {
                    path,
                    name,
                    is_dir,
                    size_bytes,
                });
            }
            self.asset_files.sort_by(|a, b| {
                b.is_dir
                    .cmp(&a.is_dir)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });
        }
    }

    pub fn set_resolution(&mut self, mode: ResolutionMode) {
        if self.res_mode != mode {
            self.res_mode = mode;
            let (w, h) = mode.dimensions();
            self.canvas.resize(w, h);
            self.rgba_scratch.resize(w * h * 4, 0);
        }
    }

    pub fn play(&mut self) {
        match self.play_mode {
            PlayMode::Stopped => {
                // Take clean snapshot for baseline isolation
                match SceneSerializer::save_to_string(&self.tree) {
                    Ok(json) => {
                        self.baseline_snapshot = Some(json);
                        self.play_mode = PlayMode::Playing;
                    }
                    Err(e) => {
                        eprintln!("[Nodus Editor] Failed to snapshot scene before play: {}", e);
                    }
                }
            }
            PlayMode::Paused => {
                self.play_mode = PlayMode::Playing;
            }
            PlayMode::Playing => {}
        }
    }

    pub fn pause(&mut self) {
        match self.play_mode {
            PlayMode::Playing => self.play_mode = PlayMode::Paused,
            PlayMode::Paused => self.play_mode = PlayMode::Playing,
            PlayMode::Stopped => {}
        }
    }

    pub fn stop(&mut self) {
        if self.play_mode != PlayMode::Stopped {
            // Restore scene from snapshot with zero state leak
            if let Some(ref json) = self.baseline_snapshot.take() {
                match SceneSerializer::load_from_string(json) {
                    Ok(restored_tree) => {
                        self.tree = restored_tree;
                    }
                    Err(e) => {
                        eprintln!("[Nodus Editor] Failed to restore scene snapshot: {}", e);
                    }
                }
            }
            self.input = InputMap::new();
            self.time = Time::new();
            self.signals = SignalBus::new();
            self.play_mode = PlayMode::Stopped;
        }
    }

    // --- M3 Hierarchy & Node Operations ---
    pub fn add_sprite2d_node(&mut self) -> NodeId {
        self.node_counter += 1;
        let name = format!("Sprite2D_{}", self.node_counter);
        let sprite = Sprite2D::new(&name, Vec2::new(32.0, 32.0), Color::WHITE);
        let parent = self.selected_node.unwrap_or_else(|| {
            self.tree.root_id().unwrap_or_else(|| {
                self.tree.set_root(Node2D::new("World"))
            })
        });
        let id = self.tree.add_child(parent, sprite).expect("Failed to add Sprite2D");
        self.tree.set_position(id, Vec2::new(100.0, 100.0));
        self.tree.update_transforms();
        self.selected_node = Some(id);
        self.set_status(format!("Added {}", name));
        id
    }

    pub fn add_node_by_class(&mut self, class_name: &str) -> Option<NodeId> {
        self.node_counter += 1;
        let name = format!("{}_{}", class_name, self.node_counter);
        let boxed_node = self.registry.create(class_name, &name)?;
        let parent = self.selected_node.unwrap_or_else(|| {
            self.tree.root_id().unwrap_or_else(|| {
                self.tree.set_root(Node2D::new("World"))
            })
        });
        let id = self.tree.add_child(parent, boxed_node)?;
        self.tree.set_position(id, Vec2::new(100.0, 100.0));
        self.tree.update_transforms();
        self.selected_node = Some(id);
        self.set_status(format!("Added {}", name));
        Some(id)
    }

    pub fn add_child_by_class(&mut self, parent_id: NodeId, class_name: &str) -> Option<NodeId> {
        self.node_counter += 1;
        let name = format!("{}_{}", class_name, self.node_counter);
        let boxed_node = self.registry.create(class_name, &name)?;
        let id = self.tree.add_child(parent_id, boxed_node)?;
        self.tree.set_position(id, Vec2::new(20.0, 20.0));
        self.tree.update_transforms();
        self.selected_node = Some(id);
        self.set_status(format!("Added child {}", name));
        Some(id)
    }

    pub fn delete_selected(&mut self) {
        if let Some(id) = self.selected_node {
            self.delete_node(id);
        }
    }

    pub fn delete_node(&mut self, id: NodeId) {
        self.tree.remove_node(id);
        if self.selected_node == Some(id) {
            self.selected_node = None;
        }
        self.tree.update_transforms();
        self.set_status("Node deleted");
    }

    pub fn duplicate_selected(&mut self) -> Option<NodeId> {
        if let Some(id) = self.selected_node {
            self.duplicate_node(id)
        } else {
            None
        }
    }

    pub fn duplicate_node(&mut self, id: NodeId) -> Option<NodeId> {
        let new_id = duplicate_subtree(&mut self.tree, &self.registry, id);
        if let Some(nid) = new_id {
            self.selected_node = Some(nid);
            self.tree.update_transforms();
            self.set_status("Node duplicated");
        }
        new_id
    }

    // --- M3 File Operations ---
    pub fn save_scene_to_path(&mut self, path: &str) -> Result<(), String> {
        let json = SceneSerializer::save_to_string(&self.tree)?;
        fs::write(path, json).map_err(|e| format!("Failed to write scene file: {}", e))?;
        self.current_scene_path = Some(path.to_string());
        self.set_status(format!("Saved scene to '{}'", path));
        self.refresh_assets();
        Ok(())
    }

    pub fn load_scene_from_path(&mut self, path: &str) -> Result<(), String> {
        let content = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read file '{}': {}", path, e))?;
        let loaded_tree = SceneSerializer::load_from_string(&content)?;
        self.tree = loaded_tree;
        self.selected_node = None;
        self.current_scene_path = Some(path.to_string());
        self.set_status(format!("Loaded scene from '{}'", path));
        Ok(())
    }
}

pub fn duplicate_subtree(
    tree: &mut SceneTree,
    registry: &NodeRegistry,
    target_id: NodeId,
) -> Option<NodeId> {
    let parent_id = tree.get_entry(target_id)?.parent?;
    duplicate_subtree_recursive(tree, registry, target_id, parent_id, Vec2::new(16.0, 16.0))
}

fn duplicate_subtree_recursive(
    tree: &mut SceneTree,
    registry: &NodeRegistry,
    source_id: NodeId,
    parent_id: NodeId,
    offset: Vec2,
) -> Option<NodeId> {
    let (class_name, name, props, local_tf, z_index, is_visible, children) = {
        let entry = tree.get_entry(source_id)?;
        let node_ref = entry.node.borrow();
        let class_name = node_ref
            .as_reflect()
            .map(|r| r.class_name().to_string())
            .unwrap_or_else(|| "Node2D".to_string());
        let props = node_ref
            .as_reflect()
            .map(|r| r.get_properties())
            .unwrap_or_default();
        (
            class_name,
            entry.name.clone(),
            props,
            entry.local_transform,
            entry.z_index,
            entry.is_visible,
            entry.children.clone(),
        )
    };

    let copy_name = format!("{}_copy", name);
    let mut new_node = registry.create(&class_name, &copy_name)?;
    if let Some(reflect) = new_node.as_reflect_mut() {
        for (prop_name, _, prop_val) in props {
            let _ = reflect.set_property(prop_name, prop_val);
        }
    }

    let new_id = tree.add_child(parent_id, new_node)?;
    tree.set_position(new_id, local_tf.origin + offset);
    tree.set_rotation(new_id, local_tf.rotation);
    tree.set_scale(new_id, local_tf.scale);
    if let Some(entry) = tree.get_entry_mut(new_id) {
        entry.z_index = z_index;
        entry.is_visible = is_visible;
    }

    for child_id in children {
        duplicate_subtree_recursive(tree, registry, child_id, new_id, Vec2::ZERO);
    }

    Some(new_id)
}

pub fn get_node_world_rect(tree: &SceneTree, node_id: NodeId) -> Option<Rect2> {
    let entry = tree.get_entry(node_id)?;
    if !entry.is_visible {
        return None;
    }
    let global_pos = entry.global_transform.origin;
    let node_ref = entry.node.borrow();

    if let Some(reflect) = node_ref.as_reflect() {
        match reflect.class_name() {
            "Sprite2D" => {
                let size = reflect
                    .get_property("size")
                    .and_then(|p| p.as_vec2())
                    .unwrap_or(Vec2::new(32.0, 32.0));
                let offset = reflect
                    .get_property("offset")
                    .and_then(|p| p.as_vec2())
                    .unwrap_or(Vec2::ZERO);
                let centered = reflect
                    .get_property("centered")
                    .and_then(|p| p.as_bool())
                    .unwrap_or(true);
                let top_left = if centered {
                    global_pos - size * 0.5 + offset
                } else {
                    global_pos + offset
                };
                Some(Rect2::new(top_left, size))
            }
            "CharacterBody2D" | "Area2D" => {
                if let Some(PropValue::Shape(shape)) = reflect.get_property("shape") {
                    match shape {
                        Shape2D::Rect(r) => Some(Rect2::new(global_pos + r.position, r.size)),
                        Shape2D::Circle { radius } => Some(Rect2::new(
                            global_pos - Vec2::new(radius, radius),
                            Vec2::new(radius * 2.0, radius * 2.0),
                        )),
                    }
                } else {
                    Some(Rect2::new(
                        global_pos - Vec2::new(12.0, 12.0),
                        Vec2::new(24.0, 24.0),
                    ))
                }
            }
            "Label" => {
                let text = reflect
                    .get_property("text")
                    .and_then(|p| p.as_string().map(|s| s.to_string()))
                    .unwrap_or_default();
                let width = (text.len() as f32 * 8.0).max(16.0);
                Some(Rect2::new(global_pos, Vec2::new(width, 16.0)))
            }
            _ => Some(Rect2::new(
                global_pos - Vec2::new(10.0, 10.0),
                Vec2::new(20.0, 20.0),
            )),
        }
    } else {
        Some(Rect2::new(
            global_pos - Vec2::new(10.0, 10.0),
            Vec2::new(20.0, 20.0),
        ))
    }
}

pub fn find_node_at_world_pos(tree: &SceneTree, world_pos: Vec2) -> Option<NodeId> {
    let mut draw_order: Vec<(NodeId, i32)> = tree
        .get_tree_order()
        .into_iter()
        .filter_map(|id| {
            tree.get_entry(id)
                .filter(|n| n.is_visible)
                .map(|n| (id, n.z_index))
        })
        .collect();

    draw_order.sort_by_key(|&(_, z)| z);

    for (id, _) in draw_order.into_iter().rev() {
        if let Some(bounds) = get_node_world_rect(tree, id) {
            if bounds.contains_point(world_pos) {
                return Some(id);
            }
        }
    }
    None
}

fn dist_to_segment_x(p: egui::Pos2, start: egui::Pos2, end_x: f32) -> f32 {
    let min_x = start.x.min(end_x);
    let max_x = start.x.max(end_x);
    if p.x >= min_x - 4.0 && p.x <= max_x + 8.0 {
        (p.y - start.y).abs()
    } else {
        (p - start).length().min((p - egui::pos2(end_x, start.y)).length())
    }
}

fn dist_to_segment_y(p: egui::Pos2, start: egui::Pos2, end_y: f32) -> f32 {
    let min_y = start.y.min(end_y);
    let max_y = start.y.max(end_y);
    if p.y >= min_y - 4.0 && p.y <= max_y + 8.0 {
        (p.x - start.x).abs()
    } else {
        (p - start).length().min((p - egui::pos2(start.x, end_y)).length())
    }
}

impl eframe::App for EditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_frame_instant);
        self.last_frame_instant = now;
        let delta = elapsed.as_secs_f32().min(0.1);
        if delta > 0.0001 {
            let current_fps = 1.0 / delta;
            self.fps = self.fps * 0.9 + current_fps * 0.1;
        }
        self.frame_count += 1;

        // If automated headless test frame count reached, exit cleanly
        if let Some(limit) = self.max_frames {
            if self.frame_count >= limit {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }

        // Keyboard Shortcuts
        if ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
            self.delete_selected();
        }
        if ctx.input(|i| (i.modifiers.command || i.modifiers.ctrl) && i.key_pressed(egui::Key::D)) {
            self.duplicate_selected();
        }
        if ctx.input(|i| (i.modifiers.command || i.modifiers.ctrl) && i.key_pressed(egui::Key::S)) {
            let path = self
                .current_scene_path
                .clone()
                .unwrap_or_else(|| "level.nodus".to_string());
            let _ = self.save_scene_to_path(&path);
        }

        // ==========================================
        // Phase 1: Engine Step (Physics & Logic)
        // Strictly separated before any UI borrows
        // ==========================================
        if self.play_mode == PlayMode::Playing {
            self.time.update();
            let physics_step = 1.0 / 60.0;
            self.physics_accumulator += delta;
            while self.physics_accumulator >= physics_step {
                self.tree
                    .physics_process(&self.input, &self.time, &mut self.signals, physics_step);
                self.physics_accumulator -= physics_step;
            }
            self.tree
                .process(&self.input, &self.time, &mut self.signals, delta);
        }

        // ==========================================
        // Phase 2: Render Software Canvas
        // ==========================================
        self.canvas.clear(Color::DARK_GRAY);
        if self.use_editor_camera || self.play_mode != PlayMode::Playing {
            self.canvas
                .set_camera_override(self.editor_camera_offset, self.editor_camera_zoom);
        } else {
            self.canvas.clear_camera_override();
        }
        self.tree
            .draw(&self.input, &self.time, &mut self.signals, &mut self.canvas);

        // ==========================================
        // Phase 3: Update Viewport Texture (Nearest-Neighbor)
        // ==========================================
        self.canvas.copy_to_rgba8(&mut self.rgba_scratch);
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [self.canvas.width, self.canvas.height],
            &self.rgba_scratch,
        );
        let texture_options = egui::TextureOptions::NEAREST;
        if let Some(tex) = &mut self.viewport_texture {
            tex.set(color_image, texture_options);
        } else {
            self.viewport_texture =
                Some(ctx.load_texture("nodus_canvas", color_image, texture_options));
        }

        // ==========================================
        // Phase 4: Editor UI Layout (Docking Structure)
        // 1. Toolbar (atas)
        // 2. Asset Browser (bawah)
        // 3. Hierarchy (kiri)
        // 4. Inspector (kanan)
        // 5. Viewport (tengah)
        // ==========================================

        // --- 1. Toolbar (atas) ---
        egui::TopBottomPanel::top("toolbar")
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("NODUS ENGINE")
                            .strong()
                            .color(Color32::from_rgb(90, 160, 240)),
                    );
                    ui.separator();

                    // Play / Pause / Stop Buttons
                    let is_playing = self.play_mode == PlayMode::Playing;
                    let is_paused = self.play_mode == PlayMode::Paused;
                    let is_stopped = self.play_mode == PlayMode::Stopped;

                    let play_btn = ui.add_enabled(
                        !is_playing,
                        egui::Button::new(if is_playing {
                            "▶ Playing"
                        } else {
                            "▶ Play"
                        })
                        .fill(if is_playing {
                            Color32::from_rgb(30, 100, 45)
                        } else {
                            Color32::from_rgb(45, 50, 60)
                        }),
                    );
                    if play_btn.clicked() {
                        self.play();
                    }

                    let pause_btn = ui.add_enabled(
                        !is_stopped,
                        egui::Button::new(if is_paused { "⏸ Paused" } else { "⏸ Pause" }).fill(
                            if is_paused {
                                Color32::from_rgb(120, 95, 20)
                            } else {
                                Color32::from_rgb(45, 50, 60)
                            },
                        ),
                    );
                    if pause_btn.clicked() {
                        self.pause();
                    }

                    let stop_btn = ui.add_enabled(
                        !is_stopped,
                        egui::Button::new("⏹ Stop").fill(if !is_stopped {
                            Color32::from_rgb(110, 35, 35)
                        } else {
                            Color32::from_rgb(45, 50, 60)
                        }),
                    );
                    if stop_btn.clicked() {
                        self.stop();
                    }

                    ui.separator();

                    // File Operations (Save / Open Scene)
                    if ui.button("💾 Save Scene").clicked() {
                        self.file_dialog_mode = FileDialogMode::Save;
                        if self.file_dialog_path.is_empty() {
                            self.file_dialog_path = self
                                .current_scene_path
                                .clone()
                                .unwrap_or_else(|| "level.nodus".to_string());
                        }
                    }

                    if ui.button("📂 Open Scene").clicked() {
                        self.file_dialog_mode = FileDialogMode::Open;
                        if self.file_dialog_path.is_empty() {
                            self.file_dialog_path = self
                                .current_scene_path
                                .clone()
                                .unwrap_or_else(|| "level.nodus".to_string());
                        }
                    }

                    ui.separator();

                    // Mode Badge
                    match self.play_mode {
                        PlayMode::Stopped => {
                            ui.colored_label(Color32::LIGHT_GRAY, "MODE: STOPPED");
                        }
                        PlayMode::Playing => {
                            ui.colored_label(
                                Color32::from_rgb(80, 230, 100),
                                "MODE: RUNNING (60 FPS)",
                            );
                        }
                        PlayMode::Paused => {
                            ui.colored_label(Color32::from_rgb(240, 200, 60), "MODE: PAUSED");
                        }
                    }

                    ui.separator();

                    // Internal Resolution Selector
                    egui::ComboBox::from_label("Internal Res")
                        .selected_text(self.res_mode.label())
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_value(
                                    &mut self.res_mode,
                                    ResolutionMode::Res320x240,
                                    ResolutionMode::Res320x240.label(),
                                )
                                .clicked()
                            {
                                self.set_resolution(ResolutionMode::Res320x240);
                            }
                            if ui
                                .selectable_value(
                                    &mut self.res_mode,
                                    ResolutionMode::Res640x360,
                                    ResolutionMode::Res640x360.label(),
                                )
                                .clicked()
                            {
                                self.set_resolution(ResolutionMode::Res640x360);
                            }
                        });

                    ui.separator();

                    // Camera Controls in Toolbar
                    ui.checkbox(&mut self.use_editor_camera, "Editor Camera");
                    if ui.button("Reset Cam").clicked() {
                        self.editor_camera_offset = Vec2::ZERO;
                        self.editor_camera_zoom = 1.0;
                    }

                    if let Some((ref msg, time)) = self.status_banner {
                        if time.elapsed().as_secs() < 4 {
                            ui.separator();
                            ui.colored_label(Color32::from_rgb(100, 220, 255), msg);
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(format!(
                            "{:.0} FPS | Nodes: {}",
                            self.fps,
                            self.tree.node_count()
                        ));
                    });
                });
            });

        // --- 2. Asset Browser (bawah) ---
        egui::TopBottomPanel::bottom("asset_browser")
            .resizable(true)
            .default_height(140.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("📁 Asset Browser").strong());
                    ui.label(format!("({})", self.asset_dir.display()));
                    if ui.button("🔄 Refresh").clicked() {
                        self.refresh_assets();
                    }

                    if let Some(ref sel) = self.selected_asset {
                        if sel.extension().and_then(|s| s.to_str()) == Some("nodus") {
                            if ui.button("📂 Load Selected Scene").clicked() {
                                let p = sel.display().to_string();
                                let _ = self.load_scene_from_path(&p);
                            }
                        }
                    }
                });
                ui.separator();

                egui::ScrollArea::horizontal().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if self.asset_files.is_empty() {
                            ui.weak("No files found in assets/ directory.");
                        }
                        for asset in &self.asset_files {
                            let is_selected = self.selected_asset.as_ref() == Some(&asset.path);
                            let icon = if asset.is_dir {
                                "📁"
                            } else if asset.name.ends_with(".png") {
                                "🖼"
                            } else if asset.name.ends_with(".nodus") {
                                "📦"
                            } else {
                                "📄"
                            };

                            let display_text = format!(
                                "{} {}\n({:.1} KB)",
                                icon,
                                asset.name,
                                asset.size_bytes as f64 / 1024.0
                            );
                            if ui.selectable_label(is_selected, display_text).clicked() {
                                self.selected_asset = Some(asset.path.clone());
                            }
                        }
                    });
                });
            });

        // --- 3. Hierarchy (kiri) ---
        let mut hierarchy_action = None;
        egui::SidePanel::left("hierarchy")
            .resizable(true)
            .default_width(240.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("🌳 Hierarchy");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(format!("{} nodes", self.tree.node_count()));
                    });
                });
                ui.separator();

                // Quick buttons: + Add Sprite2D, + Add Node, Duplicate, Delete
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button("➕ Add Sprite2D")
                        .on_hover_text("Add a new Sprite2D node")
                        .clicked()
                    {
                        hierarchy_action = Some(HierarchyAction::AddSprite2D);
                    }

                    ui.menu_button("➕ Add Node", |ui| {
                        for cname in self.registry.registered_classes() {
                            if ui.button(&cname).clicked() {
                                hierarchy_action = Some(HierarchyAction::AddNode(cname));
                                ui.close_menu();
                            }
                        }
                    });

                    let has_sel = self.selected_node.is_some();
                    if ui
                        .add_enabled(has_sel, egui::Button::new("📋 Duplicate"))
                        .on_hover_text("Duplicate selected node (Ctrl+D)")
                        .clicked()
                    {
                        if let Some(sel) = self.selected_node {
                            hierarchy_action = Some(HierarchyAction::Duplicate(sel));
                        }
                    }

                    if ui
                        .add_enabled(has_sel, egui::Button::new("🗑 Delete"))
                        .on_hover_text("Delete selected node (Del)")
                        .clicked()
                    {
                        if let Some(sel) = self.selected_node {
                            hierarchy_action = Some(HierarchyAction::Delete(sel));
                        }
                    }
                });
                ui.separator();

                egui::ScrollArea::vertical().show(ui, |ui| {
                    if let Some(root_id) = self.tree.root_id() {
                        render_hierarchy_tree(
                            ui,
                            &self.tree,
                            &self.registry,
                            root_id,
                            0,
                            &self.selected_node,
                            &mut hierarchy_action,
                        );
                    } else {
                        ui.weak("Empty scene tree.");
                        if ui.button("Create Root (World)").clicked() {
                            self.tree.set_root(Node2D::new("World"));
                        }
                    }
                });

                if self.selected_node.is_some() {
                    ui.separator();
                    if ui.button("Deselect Node").clicked() {
                        self.selected_node = None;
                    }
                }
            });

        // Execute any hierarchy action outside recursive traversal
        if let Some(action) = hierarchy_action {
            match action {
                HierarchyAction::Select(id) => {
                    self.selected_node = Some(id);
                }
                HierarchyAction::AddSprite2D => {
                    self.add_sprite2d_node();
                }
                HierarchyAction::AddNode(class_name) => {
                    self.add_node_by_class(&class_name);
                }
                HierarchyAction::AddChild(parent_id, class_name) => {
                    self.add_child_by_class(parent_id, &class_name);
                }
                HierarchyAction::Duplicate(id) => {
                    self.duplicate_node(id);
                }
                HierarchyAction::Delete(id) => {
                    self.delete_node(id);
                }
            }
        }

        // --- 4. Inspector (kanan) ---
        egui::SidePanel::right("inspector")
            .resizable(true)
            .default_width(280.0)
            .show(ctx, |ui| {
                ui.heading("⚙ Inspector");
                ui.separator();

                egui::ScrollArea::vertical().show(ui, |ui| {
                    if let Some(sel_id) = self.selected_node {
                        render_inspector_node(ui, &mut self.tree, sel_id);
                    } else {
                        ui.vertical_centered(|ui| {
                            ui.add_space(20.0);
                            ui.weak("Select a node in the Hierarchy");
                            ui.weak("or click an object in the Viewport");
                            ui.weak("to view and edit properties.");
                        });
                    }
                });
            });

        // --- 5. Viewport (tengah) ---
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("🖥 Viewport").strong());
                let cam_name = if self.use_editor_camera {
                    "Editor Camera"
                } else {
                    "Gameplay Camera"
                };
                ui.weak(format!(
                    "| Camera: {} | Cam Pos: ({:.0}, {:.0}) | Zoom: {:.2}x | Res: {}x{}",
                    cam_name,
                    self.editor_camera_offset.x,
                    self.editor_camera_offset.y,
                    self.editor_camera_zoom,
                    self.canvas.width,
                    self.canvas.height
                ));
            });
            ui.separator();

            let available_size = ui.available_size();
            let canvas_w = self.canvas.width as f32;
            let canvas_h = self.canvas.height as f32;
            let aspect = canvas_w / canvas_h;

            let mut fit_w = available_size.x;
            let mut fit_h = fit_w / aspect;
            if fit_h > available_size.y {
                fit_h = available_size.y;
                fit_w = fit_h * aspect;
            }

            let display_size = EguiVec2::new(fit_w.max(32.0), fit_h.max(24.0));

            if let Some(texture) = &self.viewport_texture {
                let (rect, response) =
                    ui.allocate_exact_size(display_size, egui::Sense::click_and_drag());
                ui.painter().image(
                    texture.id(),
                    rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );

                let painter = ui.painter_at(rect);

                // Viewport coordinate transformation helpers
                let world_to_egui = |world_pos: Vec2| -> egui::Pos2 {
                    let canvas_pos = self.canvas.world_to_screen(world_pos);
                    egui::pos2(
                        rect.left() + (canvas_pos.x / canvas_w) * rect.width(),
                        rect.top() + (canvas_pos.y / canvas_h) * rect.height(),
                    )
                };

                let egui_to_world = |egui_pos: egui::Pos2| -> Vec2 {
                    let u = (egui_pos.x - rect.left()) / rect.width();
                    let v = (egui_pos.y - rect.top()) / rect.height();
                    let cx = u * canvas_w;
                    let cy = v * canvas_h;
                    self.canvas.screen_to_world(Vec2::new(cx, cy))
                };

                // Render Selection Box & Gizmo Handles
                if let Some(sel_id) = self.selected_node {
                    if let Some(entry) = self.tree.get_entry(sel_id) {
                        let global_pos = entry.global_transform.origin;
                        let center_screen = world_to_egui(global_pos);

                        // 1. Selection Bounding Box Outline
                        if let Some(bounds) = get_node_world_rect(&self.tree, sel_id) {
                            let p_min = world_to_egui(bounds.position);
                            let p_max = world_to_egui(bounds.position + bounds.size);
                            let screen_rect = egui::Rect::from_min_max(
                                egui::pos2(p_min.x.min(p_max.x), p_min.y.min(p_max.y)),
                                egui::pos2(p_min.x.max(p_max.x), p_min.y.max(p_max.y)),
                            );
                            painter.rect_stroke(
                                screen_rect,
                                0.0,
                                egui::Stroke::new(1.5f32, Color32::from_rgb(0, 210, 255)),
                                StrokeKind::Outside,
                            );
                        }

                        // 2. Gizmo Translation Arrows & Handles
                        let handle_len = 50.0;
                        let x_end = center_screen + egui::vec2(handle_len, 0.0);
                        let y_end = center_screen + egui::vec2(0.0, handle_len);

                        // X-Axis (Red)
                        let x_color = if self.gizmo_mode == GizmoDragMode::TranslateX {
                            Color32::from_rgb(255, 120, 120)
                        } else {
                            Color32::from_rgb(235, 60, 60)
                        };
                        painter.line_segment(
                            [center_screen, x_end],
                            egui::Stroke::new(2.5f32, x_color),
                        );
                        let x_tip = x_end;
                        let x_top = x_end + egui::vec2(-8.0, -5.0);
                        let x_bot = x_end + egui::vec2(-8.0, 5.0);
                        painter.add(egui::Shape::convex_polygon(
                            vec![x_tip, x_top, x_bot],
                            x_color,
                            egui::Stroke::NONE,
                        ));
                        painter.text(
                            x_end + egui::vec2(6.0, -6.0),
                            egui::Align2::LEFT_CENTER,
                            "X",
                            egui::FontId::monospace(11.0),
                            x_color,
                        );

                        // Y-Axis (Green)
                        let y_color = if self.gizmo_mode == GizmoDragMode::TranslateY {
                            Color32::from_rgb(120, 255, 140)
                        } else {
                            Color32::from_rgb(60, 220, 90)
                        };
                        painter.line_segment(
                            [center_screen, y_end],
                            egui::Stroke::new(2.5f32, y_color),
                        );
                        let y_tip = y_end;
                        let y_left = y_end + egui::vec2(-5.0, -8.0);
                        let y_right = y_end + egui::vec2(5.0, -8.0);
                        painter.add(egui::Shape::convex_polygon(
                            vec![y_tip, y_left, y_right],
                            y_color,
                            egui::Stroke::NONE,
                        ));
                        painter.text(
                            y_end + egui::vec2(6.0, 6.0),
                            egui::Align2::LEFT_CENTER,
                            "Y",
                            egui::FontId::monospace(11.0),
                            y_color,
                        );

                        // Center Box Handle (Yellow)
                        let center_box =
                            egui::Rect::from_center_size(center_screen, egui::vec2(12.0, 12.0));
                        let center_color = if self.gizmo_mode == GizmoDragMode::TranslateFree {
                            Color32::from_rgb(255, 255, 120)
                        } else {
                            Color32::from_rgb(255, 220, 40)
                        };
                        painter.rect_filled(center_box, 2.0, center_color);
                        painter.rect_stroke(center_box, 2.0, egui::Stroke::new(1.0f32, Color32::BLACK), StrokeKind::Outside);
                    }
                }

                // Viewport Controls & Interactions
                let is_middle_drag = response.dragged_by(egui::PointerButton::Middle);
                let is_alt_drag = ui.input(|i| i.modifiers.alt)
                    && response.dragged_by(egui::PointerButton::Primary);

                if is_middle_drag || is_alt_drag {
                    // Pan Editor Camera
                    let delta_px = response.drag_delta();
                    let scale_factor = (canvas_w / display_size.x) / self.editor_camera_zoom;
                    self.editor_camera_offset.x -= delta_px.x * scale_factor;
                    self.editor_camera_offset.y -= delta_px.y * scale_factor;
                } else {
                    // Selection & Gizmo Manipulation
                    let pointer_pos = ctx.input(|i| i.pointer.interact_pos());
                    let just_pressed = ctx.input(|i| i.pointer.primary_pressed());

                    if let Some(pos) = pointer_pos {
                        if rect.contains(pos) && just_pressed {
                            let mut handle_hit = false;
                            if let Some(sel_id) = self.selected_node {
                                let node_pos = self.tree.get_global_position(sel_id);
                                let center_screen = world_to_egui(node_pos);

                                let center_box = egui::Rect::from_center_size(
                                    center_screen,
                                    egui::vec2(16.0, 16.0),
                                );
                                if center_box.contains(pos) {
                                    self.gizmo_mode = GizmoDragMode::TranslateFree;
                                    self.is_dragging_gizmo = true;
                                    handle_hit = true;
                                } else if dist_to_segment_x(pos, center_screen, center_screen.x + 50.0)
                                    <= 8.0
                                {
                                    self.gizmo_mode = GizmoDragMode::TranslateX;
                                    self.is_dragging_gizmo = true;
                                    handle_hit = true;
                                } else if dist_to_segment_y(pos, center_screen, center_screen.y + 50.0)
                                    <= 8.0
                                {
                                    self.gizmo_mode = GizmoDragMode::TranslateY;
                                    self.is_dragging_gizmo = true;
                                    handle_hit = true;
                                } else if let Some(bounds) =
                                    get_node_world_rect(&self.tree, sel_id)
                                {
                                    let p_min = world_to_egui(bounds.position);
                                    let p_max = world_to_egui(bounds.position + bounds.size);
                                    let obj_rect = egui::Rect::from_min_max(
                                        egui::pos2(p_min.x.min(p_max.x), p_min.y.min(p_max.y)),
                                        egui::pos2(p_min.x.max(p_max.x), p_min.y.max(p_max.y)),
                                    );
                                    if obj_rect.contains(pos) {
                                        self.gizmo_mode = GizmoDragMode::TranslateFree;
                                        self.is_dragging_gizmo = true;
                                        handle_hit = true;
                                    }
                                }
                            }

                            if !handle_hit {
                                // Hit-test against all objects in the scene
                                let world_mouse = egui_to_world(pos);
                                let hit_node = find_node_at_world_pos(&self.tree, world_mouse);
                                if let Some(hit_id) = hit_node {
                                    self.selected_node = Some(hit_id);
                                    self.gizmo_mode = GizmoDragMode::TranslateFree;
                                    self.is_dragging_gizmo = true;
                                } else {
                                    self.selected_node = None;
                                    self.gizmo_mode = GizmoDragMode::None;
                                    self.is_dragging_gizmo = false;
                                }
                            }
                        }
                    }

                    // Dragging Gizmo
                    if self.is_dragging_gizmo
                        && response.dragged_by(egui::PointerButton::Primary)
                    {
                        if let Some(sel_id) = self.selected_node {
                            let drag_delta = response.drag_delta();
                            let px_to_canvas = canvas_w / display_size.x;
                            let canvas_to_world = 1.0 / self.editor_camera_zoom;
                            let scale = px_to_canvas * canvas_to_world;

                            let mut dx = drag_delta.x * scale;
                            let mut dy = drag_delta.y * scale;
                            match self.gizmo_mode {
                                GizmoDragMode::TranslateX => dy = 0.0,
                                GizmoDragMode::TranslateY => dx = 0.0,
                                _ => {}
                            }

                            let cur_pos = self.tree.get_position(sel_id);
                            self.tree.set_position(sel_id, cur_pos + Vec2::new(dx, dy));
                            self.tree.update_transforms();
                        }
                    }

                    if ctx.input(|i| i.pointer.any_released()) {
                        self.is_dragging_gizmo = false;
                        self.gizmo_mode = GizmoDragMode::None;
                    }
                }

                // Zoom: Mouse wheel scroll over viewport
                if response.hovered() {
                    let scroll_y = ui.input(|i| i.raw_scroll_delta.y);
                    if scroll_y > 0.0 {
                        self.editor_camera_zoom = (self.editor_camera_zoom * 1.15).clamp(0.1, 10.0);
                    } else if scroll_y < 0.0 {
                        self.editor_camera_zoom = (self.editor_camera_zoom / 1.15).clamp(0.1, 10.0);
                    }
                }
            }

            ui.weak(
                "Controls: Left-Click to Select/Drag Object | Drag Red/Green Arrow for Axis Lock | Middle-Click Drag to Pan | Mouse Wheel to Zoom",
            );
        });

        // --- File Operations GUI Modal Window ---
        if self.file_dialog_mode != FileDialogMode::None {
            let is_save = self.file_dialog_mode == FileDialogMode::Save;
            let title = if is_save {
                "💾 Save Scene (.nodus)"
            } else {
                "📂 Open Scene (.nodus)"
            };

            egui::Window::new(title)
                .collapsible(false)
                .resizable(false)
                .default_width(380.0)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    ui.label("Select a file or enter a filename (.nodus):");
                    ui.add_space(4.0);

                    let mut nodus_files = Vec::new();
                    if let Ok(entries) = fs::read_dir(".") {
                        for e in entries.flatten() {
                            let path = e.path();
                            if path.extension().and_then(|s| s.to_str()) == Some("nodus") {
                                nodus_files.push(path);
                            }
                        }
                    }
                    if let Ok(entries) = fs::read_dir("assets") {
                        for e in entries.flatten() {
                            let path = e.path();
                            if path.extension().and_then(|s| s.to_str()) == Some("nodus") {
                                nodus_files.push(path);
                            }
                        }
                    }
                    nodus_files.sort();

                    if !nodus_files.is_empty() {
                        ui.label(egui::RichText::new("Existing scene files:").strong());
                        egui::ScrollArea::vertical()
                            .max_height(100.0)
                            .show(ui, |ui| {
                                for path in nodus_files {
                                    let path_str = path.display().to_string();
                                    let is_curr = self.file_dialog_path == path_str;
                                    if ui.selectable_label(is_curr, &path_str).clicked() {
                                        self.file_dialog_path = path_str;
                                    }
                                }
                            });
                        ui.separator();
                    }

                    ui.horizontal(|ui| {
                        ui.label("File path:");
                        ui.text_edit_singleline(&mut self.file_dialog_path);
                    });

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if is_save {
                            if ui.button("💾 Save").clicked() {
                                let mut path = self.file_dialog_path.trim().to_string();
                                if path.is_empty() {
                                    path = "level.nodus".to_string();
                                }
                                if !path.ends_with(".nodus") {
                                    path.push_str(".nodus");
                                }
                                if let Err(e) = self.save_scene_to_path(&path) {
                                    self.set_status(format!("Error saving scene: {}", e));
                                } else {
                                    self.file_dialog_mode = FileDialogMode::None;
                                }
                            }
                        } else if ui.button("📂 Open").clicked() {
                            let path = self.file_dialog_path.trim().to_string();
                            if let Err(e) = self.load_scene_from_path(&path) {
                                self.set_status(format!("Error opening scene: {}", e));
                            } else {
                                self.file_dialog_mode = FileDialogMode::None;
                            }
                        }

                        if ui.button("Cancel").clicked() {
                            self.file_dialog_mode = FileDialogMode::None;
                        }
                    });
                });
        }

        // Keep 60 FPS update loop
        ctx.request_repaint();
    }
}

fn render_hierarchy_tree(
    ui: &mut egui::Ui,
    tree: &SceneTree,
    registry: &NodeRegistry,
    node_id: NodeId,
    depth: usize,
    selected: &Option<NodeId>,
    action: &mut Option<HierarchyAction>,
) {
    let entry = match tree.get_entry(node_id) {
        Some(e) => e,
        None => return,
    };

    let class_name = {
        let node_ref = entry.node.borrow();
        node_ref
            .as_reflect()
            .map(|r| r.class_name().to_string())
            .unwrap_or_else(|| "Node".to_string())
    };

    let icon = match class_name.as_str() {
        "Camera2D" => "📷",
        "CharacterBody2D" => "🏃",
        "Sprite2D" => "🖼",
        "Label" => "🏷",
        "Timer" => "⏱",
        "Area2D" => "⭕",
        _ => "🔲",
    };

    let is_selected = *selected == Some(node_id);
    let label = format!(
        "{:indent$}{} {} [{}]",
        "",
        icon,
        entry.name,
        entry.id.0,
        indent = depth * 2
    );

    let response = ui.selectable_label(is_selected, label);
    if response.clicked() {
        *action = Some(HierarchyAction::Select(node_id));
    }

    response.context_menu(|ui| {
        ui.menu_button("➕ Add Child", |ui| {
            for cname in registry.registered_classes() {
                if ui.button(&cname).clicked() {
                    *action = Some(HierarchyAction::AddChild(node_id, cname));
                    ui.close_menu();
                }
            }
        });
        if ui.button("📋 Duplicate").clicked() {
            *action = Some(HierarchyAction::Duplicate(node_id));
            ui.close_menu();
        }
        if ui.button("🗑 Delete").clicked() {
            *action = Some(HierarchyAction::Delete(node_id));
            ui.close_menu();
        }
    });

    let children = entry.children.clone();

    for child_id in children {
        render_hierarchy_tree(
            ui,
            tree,
            registry,
            child_id,
            depth + 1,
            selected,
            action,
        );
    }
}

fn render_inspector_node(ui: &mut egui::Ui, tree: &mut SceneTree, node_id: NodeId) {
    let entry = match tree.get_entry(node_id) {
        Some(e) => e,
        None => return,
    };

    let mut name = entry.name.clone();
    let id_num = entry.id.0;
    let node_rc = entry.node.clone();
    let mut local_pos = entry.local_transform.origin;
    let mut local_rot = entry.local_transform.rotation.to_degrees();
    let mut local_scale = entry.local_transform.scale;
    let mut z_index = entry.z_index;
    let mut is_visible = entry.is_visible;

    let (class_name, props) = {
        let node_ref = node_rc.borrow();
        if let Some(reflect) = node_ref.as_reflect() {
            (reflect.class_name().to_string(), reflect.get_properties())
        } else {
            ("Unknown".to_string(), Vec::new())
        }
    };

    ui.horizontal(|ui| {
        ui.heading("Node:");
        if ui.text_edit_singleline(&mut name).changed() {
            tree.set_node_name(node_id, &name);
        }
        ui.weak(format!("[ID: {} - {}]", id_num, class_name));
    });
    ui.separator();

    // 1. Transform Section
    egui::CollapsingHeader::new("Transform & Display")
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Position X:");
                if ui
                    .add(egui::DragValue::new(&mut local_pos.x).speed(1.0))
                    .changed()
                {
                    tree.set_position(node_id, local_pos);
                }
                ui.label("Y:");
                if ui
                    .add(egui::DragValue::new(&mut local_pos.y).speed(1.0))
                    .changed()
                {
                    tree.set_position(node_id, local_pos);
                }
            });

            ui.horizontal(|ui| {
                ui.label("Rotation (deg):");
                if ui
                    .add(egui::DragValue::new(&mut local_rot).speed(1.0))
                    .changed()
                {
                    tree.set_rotation(node_id, local_rot.to_radians());
                }
            });

            ui.horizontal(|ui| {
                ui.label("Scale X:");
                if ui
                    .add(egui::DragValue::new(&mut local_scale.x).speed(0.05))
                    .changed()
                {
                    tree.set_scale(node_id, local_scale);
                }
                ui.label("Y:");
                if ui
                    .add(egui::DragValue::new(&mut local_scale.y).speed(0.05))
                    .changed()
                {
                    tree.set_scale(node_id, local_scale);
                }
            });

            ui.horizontal(|ui| {
                ui.label("Z-Index:");
                if ui
                    .add(egui::DragValue::new(&mut z_index).speed(1))
                    .changed()
                {
                    if let Some(entry_mut) = tree.get_entry_mut(node_id) {
                        entry_mut.z_index = z_index;
                    }
                }
            });

            if ui.checkbox(&mut is_visible, "Visible").changed() {
                if let Some(entry_mut) = tree.get_entry_mut(node_id) {
                    entry_mut.is_visible = is_visible;
                }
            }
        });

    ui.separator();

    // 2. Node-Specific Properties via Trait ReflectNode
    let mut props_to_set = Vec::new();

    egui::CollapsingHeader::new(format!("Properties ({})", class_name))
        .default_open(true)
        .show(ui, |ui| {
            if props.is_empty() {
                ui.weak("No reflection properties implemented for this node.");
                return;
            }

            for (prop_name, _prop_type, prop_val) in props {
                ui.horizontal(|ui| {
                    ui.label(format!("{}:", prop_name));
                    match prop_val {
                        PropValue::Float(mut f) => {
                            if ui.add(egui::DragValue::new(&mut f).speed(0.1)).changed() {
                                props_to_set.push((prop_name.to_string(), PropValue::Float(f)));
                            }
                        }
                        PropValue::Int(mut i) => {
                            if ui.add(egui::DragValue::new(&mut i).speed(1)).changed() {
                                props_to_set.push((prop_name.to_string(), PropValue::Int(i)));
                            }
                        }
                        PropValue::Bool(mut b) => {
                            if ui.checkbox(&mut b, "").changed() {
                                props_to_set.push((prop_name.to_string(), PropValue::Bool(b)));
                            }
                        }
                        PropValue::String(mut s) => {
                            if ui.text_edit_singleline(&mut s).changed() {
                                props_to_set
                                    .push((prop_name.to_string(), PropValue::String(s)));
                            }
                        }
                        PropValue::Vec2(mut v) => {
                            ui.label("X");
                            let cx =
                                ui.add(egui::DragValue::new(&mut v.x).speed(1.0)).changed();
                            ui.label("Y");
                            let cy =
                                ui.add(egui::DragValue::new(&mut v.y).speed(1.0)).changed();
                            if cx || cy {
                                props_to_set.push((prop_name.to_string(), PropValue::Vec2(v)));
                            }
                        }
                        PropValue::Color(c) => {
                            let mut color_arr = [c.r, c.g, c.b];
                            if ui.color_edit_button_srgb(&mut color_arr).changed() {
                                let new_color =
                                    Color::rgba(color_arr[0], color_arr[1], color_arr[2], c.a);
                                props_to_set
                                    .push((prop_name.to_string(), PropValue::Color(new_color)));
                            }
                            ui.label(format!("RGB({}, {}, {})", c.r, c.g, c.b));
                        }
                        PropValue::Shape(shape) => match shape {
                            Shape2D::Rect(mut r) => {
                                ui.label("W");
                                let cw = ui
                                    .add(egui::DragValue::new(&mut r.size.x).speed(1.0))
                                    .changed();
                                ui.label("H");
                                let ch = ui
                                    .add(egui::DragValue::new(&mut r.size.y).speed(1.0))
                                    .changed();
                                if cw || ch {
                                    props_to_set.push((
                                        prop_name.to_string(),
                                        PropValue::Shape(Shape2D::Rect(r)),
                                    ));
                                }
                            }
                            Shape2D::Circle { mut radius } => {
                                ui.label("R");
                                if ui
                                    .add(egui::DragValue::new(&mut radius).speed(0.5))
                                    .changed()
                                {
                                    props_to_set.push((
                                        prop_name.to_string(),
                                        PropValue::Shape(Shape2D::Circle { radius }),
                                    ));
                                }
                            }
                        },
                    }
                });
            }
        });

    // Apply changed properties back to the node
    if !props_to_set.is_empty() {
        let mut node_mut = node_rc.borrow_mut();
        if let Some(reflect_mut) = node_mut.as_reflect_mut() {
            for (pname, pval) in props_to_set {
                let _ = reflect_mut.set_property(&pname, pval);
            }
        }
    }
}

pub fn create_default_scene() -> SceneTree {
    let mut tree = SceneTree::new();
    let root_id = tree.set_root(Node2D::new("World"));

    // Ground platform
    let ground = Sprite2D::new("Ground", Vec2::new(320.0, 32.0), Color::rgb(60, 160, 75));
    let ground_id = tree.add_child(root_id, ground).unwrap();
    tree.set_position(ground_id, Vec2::new(160.0, 224.0));

    // Player character
    let player = CharacterBody2D::new(
        "Player",
        Shape2D::Rect(Rect2::from_xywh(-10.0, -10.0, 20.0, 20.0)),
    );
    let player_id = tree.add_child(root_id, player).unwrap();
    tree.set_position(player_id, Vec2::new(80.0, 190.0));

    // Player sprite child
    let player_sprite = Sprite2D::new(
        "PlayerSprite",
        Vec2::new(20.0, 20.0),
        Color::rgb(60, 140, 230),
    );
    let _sprite_id = tree.add_child(player_id, player_sprite).unwrap();

    // Gameplay Camera attached to player
    let camera = Camera2D::new("PlayerCamera");
    let _cam_id = tree.add_child(player_id, camera).unwrap();

    // Collectible Coin
    let coin = Sprite2D::new("Coin", Vec2::new(12.0, 12.0), Color::YELLOW);
    let coin_id = tree.add_child(root_id, coin).unwrap();
    tree.set_position(coin_id, Vec2::new(180.0, 170.0));

    // Obstacle block
    let obstacle = Sprite2D::new("Obstacle", Vec2::new(24.0, 48.0), Color::rgb(200, 70, 70));
    let obs_id = tree.add_child(root_id, obstacle).unwrap();
    tree.set_position(obs_id, Vec2::new(240.0, 184.0));

    // HUD Label
    let hud = Label::new("GameHUD", "Nodus Engine v0.1");
    let hud_id = tree.add_child(root_id, hud).unwrap();
    tree.set_position(hud_id, Vec2::new(8.0, 8.0));

    tree
}

fn ensure_asset_dir(dir: &Path) {
    if !dir.exists() {
        let _ = fs::create_dir_all(dir);
    }

    // Create a sample PNG texture if none exists
    let sample_png = dir.join("player_icon.png");
    if !sample_png.exists() {
        let width = 16u32;
        let height = 16u32;
        let mut img_buf = image::RgbaImage::new(width, height);
        for y in 0..height {
            for x in 0..width {
                if x == 0 || x == width - 1 || y == 0 || y == height - 1 {
                    img_buf.put_pixel(x, y, image::Rgba([40, 40, 40, 255]));
                } else if (x + y) % 2 == 0 {
                    img_buf.put_pixel(x, y, image::Rgba([60, 140, 230, 255]));
                } else {
                    img_buf.put_pixel(x, y, image::Rgba([90, 180, 255, 255]));
                }
            }
        }
        let _ = img_buf.save(&sample_png);
    }
}

fn main() -> Result<(), eframe::Error> {
    // 1. Parse Command Line Arguments
    let args: Vec<String> = std::env::args().collect();
    let mut max_frames = None;
    let mut scene_file = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--frames" => {
                if i + 1 < args.len() {
                    max_frames = args[i + 1].parse::<u64>().ok();
                    i += 1;
                }
            }
            "--headless-test" => {
                max_frames = Some(60);
            }
            "--help" | "-h" => {
                println!("Nodus Engine — Editor");
                println!("Usage: nodus-editor [options] [scene_file.nodus]");
                println!("Options:");
                println!("  --frames <N>      Run for N frames and exit (useful for automated testing/CI)");
                println!("  --headless-test   Run 60 frames and exit");
                println!("  -h, --help        Show this help text");
                return Ok(());
            }
            arg if !arg.starts_with('-') => {
                scene_file = Some(arg.to_string());
            }
            _ => {}
        }
        i += 1;
    }

    // 2. Display Server Probe
    let has_wayland =
        std::env::var("WAYLAND_DISPLAY").is_ok() || std::env::var("WAYLAND_SOCKET").is_ok();
    let has_x11 = std::env::var("DISPLAY").is_ok();

    if !has_wayland && !has_x11 {
        eprintln!("[Nodus Editor] Error: No display server detected (neither DISPLAY nor WAYLAND_DISPLAY is set).");
        eprintln!("[Nodus Editor] To run in a headless environment, use Xvfb: 'xvfb-run -a cargo run --bin nodus-editor'");
        eprintln!("[Nodus Editor] Or export DISPLAY=:0");
        std::process::exit(1);
    }

    // 3. Eframe Window Setup with Glow (OpenGL) Backend
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 720.0])
            .with_min_inner_size([800.0, 500.0])
            .with_title("Nodus Engine — Editor"),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    // 4. Graceful Window Initialization & Wayland Fallback
    let scene_path_clone = scene_file.clone();
    let run_res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eframe::run_native(
            "Nodus Engine — Editor",
            native_options.clone(),
            Box::new(move |cc| {
                Ok(Box::new(EditorApp::new(
                    cc,
                    max_frames,
                    scene_path_clone.as_deref(),
                )))
            }),
        )
    }));

    match run_res {
        Ok(result) => result,
        Err(panic_err) => {
            eprintln!(
                "[Nodus Editor] Warning: Window crashed or panicked during run: {:?}",
                panic_err
            );
            if std::env::var("WAYLAND_DISPLAY").is_ok() && std::env::var("DISPLAY").is_ok() {
                eprintln!("[Nodus Editor] Detected Wayland failure. Falling back to X11...");
                std::env::remove_var("WAYLAND_DISPLAY");
                eframe::run_native(
                    "Nodus Engine — Editor (X11 Fallback)",
                    native_options,
                    Box::new(move |cc| {
                        Ok(Box::new(EditorApp::new(
                            cc,
                            max_frames,
                            scene_file.as_deref(),
                        )))
                    }),
                )
            } else {
                Err(eframe::Error::AppCreation(
                    "Window crashed with unrecoverable display error"
                        .to_string()
                        .into(),
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_app() -> EditorApp {
        EditorApp {
            tree: create_default_scene(),
            canvas: Canvas::new(320, 240),
            input: InputMap::new(),
            time: Time::new(),
            signals: SignalBus::new(),
            registry: NodeRegistry::new(),
            play_mode: PlayMode::Stopped,
            baseline_snapshot: None,
            editor_camera_offset: Vec2::ZERO,
            editor_camera_zoom: 1.0,
            use_editor_camera: true,
            res_mode: ResolutionMode::Res320x240,
            rgba_scratch: vec![0u8; 320 * 240 * 4],
            viewport_texture: None,
            selected_node: None,
            node_counter: 100,
            gizmo_mode: GizmoDragMode::None,
            is_dragging_gizmo: false,
            file_dialog_mode: FileDialogMode::None,
            file_dialog_path: "level.nodus".to_string(),
            current_scene_path: None,
            status_banner: None,
            asset_dir: PathBuf::from("assets"),
            asset_files: Vec::new(),
            selected_asset: None,
            last_frame_instant: Instant::now(),
            fps: 60.0,
            frame_count: 0,
            physics_accumulator: 0.0,
            max_frames: None,
        }
    }

    #[test]
    fn test_editor_default_scene() {
        let tree = create_default_scene();
        assert!(tree.root_id().is_some());
        assert!(tree.node_count() >= 7);
    }

    #[test]
    fn test_editor_play_stop_snapshot() {
        let mut app = create_test_app();
        let baseline_count = app.tree.node_count();
        let root_id = app.tree.root_id().unwrap();
        let player_id = app
            .tree
            .find_node(root_id, "Player")
            .expect("Player node exists");
        let orig_pos = app.tree.get_position(player_id);

        app.play();
        assert_eq!(app.play_mode, PlayMode::Playing);
        assert!(app.baseline_snapshot.is_some());

        app.tree
            .set_position(player_id, orig_pos + Vec2::new(100.0, 50.0));
        assert_ne!(app.tree.get_position(player_id), orig_pos);

        app.pause();
        assert_eq!(app.play_mode, PlayMode::Paused);

        app.stop();
        assert_eq!(app.play_mode, PlayMode::Stopped);
        assert!(app.baseline_snapshot.is_none());
        assert_eq!(app.tree.node_count(), baseline_count);
        assert_eq!(app.tree.get_position(player_id), orig_pos);
    }

    #[test]
    fn test_editor_resolution_switch() {
        let mut app = create_test_app();
        assert_eq!(app.canvas.width, 320);
        assert_eq!(app.canvas.height, 240);

        app.set_resolution(ResolutionMode::Res640x360);
        assert_eq!(app.canvas.width, 640);
        assert_eq!(app.canvas.height, 360);
        assert_eq!(app.rgba_scratch.len(), 640 * 360 * 4);
    }

    #[test]
    fn test_m3_hierarchy_add_duplicate_delete() {
        let mut app = create_test_app();
        let initial_count = app.tree.node_count();

        // 1. Add Sprite2D
        let sprite_id = app.add_sprite2d_node();
        assert_eq!(app.tree.node_count(), initial_count + 1);
        assert_eq!(app.selected_node, Some(sprite_id));

        // 2. Duplicate Sprite2D
        let dup_id = app.duplicate_node(sprite_id).expect("Duplicate succeeds");
        assert_eq!(app.tree.node_count(), initial_count + 2);
        assert_eq!(app.selected_node, Some(dup_id));
        let orig_pos = app.tree.get_position(sprite_id);
        let dup_pos = app.tree.get_position(dup_id);
        assert_eq!(dup_pos, orig_pos + Vec2::new(16.0, 16.0));

        // 3. Delete duplicated node
        app.delete_node(dup_id);
        assert_eq!(app.tree.node_count(), initial_count + 1);
        assert_eq!(app.selected_node, None);
        assert!(app.tree.get_entry(dup_id).is_none());
    }

    #[test]
    fn test_m3_inspector_reflection_realtime_edit() {
        let mut app = create_test_app();
        let sprite_id = app.add_sprite2d_node();

        // Check and edit position
        let new_pos = Vec2::new(150.0, 75.0);
        app.tree.set_position(sprite_id, new_pos);
        assert_eq!(app.tree.get_position(sprite_id), new_pos);

        // Edit size and color via ReflectNode
        {
            let entry = app.tree.get_entry(sprite_id).unwrap();
            let mut node_mut = entry.node.borrow_mut();
            let reflect = node_mut.as_reflect_mut().expect("Sprite2D implements ReflectNode");
            reflect
                .set_property("size", PropValue::Vec2(Vec2::new(48.0, 64.0)))
                .unwrap();
            reflect
                .set_property("color", PropValue::Color(Color::RED))
                .unwrap();
        }

        // Verify properties took effect
        {
            let entry = app.tree.get_entry(sprite_id).unwrap();
            let node_ref = entry.node.borrow();
            let reflect = node_ref.as_reflect().unwrap();
            assert_eq!(
                reflect.get_property("size"),
                Some(PropValue::Vec2(Vec2::new(48.0, 64.0)))
            );
            assert_eq!(
                reflect.get_property("color"),
                Some(PropValue::Color(Color::RED))
            );
        }
    }

    #[test]
    fn test_m3_viewport_point_in_rect_and_gizmo() {
        let mut app = create_test_app();
        app.tree.update_transforms();

        // 1. Hit test known obstacle at (240.0, 184.0) with size (24.0, 48.0)
        let root = app.tree.root_id().unwrap();
        let obs_id = app.tree.find_node(root, "Obstacle").unwrap();

        // Center of obstacle should hit
        let hit = find_node_at_world_pos(&app.tree, Vec2::new(240.0, 184.0));
        assert_eq!(hit, Some(obs_id));

        // Off point should miss
        let miss = find_node_at_world_pos(&app.tree, Vec2::new(999.0, 999.0));
        assert_eq!(miss, None);

        // 2. Gizmo translation simulation
        let orig_pos = app.tree.get_position(obs_id);
        let drag_delta = Vec2::new(15.0, -10.0);
        app.tree.set_position(obs_id, orig_pos + drag_delta);
        app.tree.update_transforms();
        assert_eq!(app.tree.get_position(obs_id), orig_pos + drag_delta);
    }

    #[test]
    fn test_m3_scene_save_open_gui_workflow() {
        let mut app = create_test_app();
        let temp_scene_path = "target/m3_test_level.nodus";

        // Acceptance workflow:
        // 1. User adds Sprite2D
        let sprite_id = app.add_sprite2d_node();

        // 2. User drags position in viewport
        let target_pos = Vec2::new(210.0, 135.0);
        app.tree.set_position(sprite_id, target_pos);

        // 3. User edits size & color in Inspector
        let target_size = Vec2::new(42.0, 56.0);
        let target_color = Color::rgb(215, 80, 160);
        {
            let entry = app.tree.get_entry(sprite_id).unwrap();
            let mut node_mut = entry.node.borrow_mut();
            let reflect = node_mut.as_reflect_mut().unwrap();
            reflect.set_property("size", PropValue::Vec2(target_size)).unwrap();
            reflect.set_property("color", PropValue::Color(target_color)).unwrap();
        }

        // 4. User saves scene to .nodus
        app.save_scene_to_path(temp_scene_path)
            .expect("Save scene succeeds");
        assert!(Path::new(temp_scene_path).exists());

        // 5. User opens scene again -> identical layout restored
        let mut new_app = create_test_app();
        new_app
            .load_scene_from_path(temp_scene_path)
            .expect("Load scene succeeds");

        assert_eq!(new_app.tree.node_count(), app.tree.node_count());
        let loaded_sprite_id = new_app
            .tree
            .find_node(new_app.tree.root_id().unwrap(), "Sprite2D_101")
            .expect("Sprite node restored");

        assert_eq!(new_app.tree.get_position(loaded_sprite_id), target_pos);

        let entry = new_app.tree.get_entry(loaded_sprite_id).unwrap();
        let node_ref = entry.node.borrow();
        let reflect = node_ref.as_reflect().unwrap();
        assert_eq!(
            reflect.get_property("size"),
            Some(PropValue::Vec2(target_size))
        );
        assert_eq!(
            reflect.get_property("color"),
            Some(PropValue::Color(target_color))
        );

        let _ = fs::remove_file(temp_scene_path);
    }
}
