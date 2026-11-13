use eframe::egui::{self, Color32, Vec2 as EguiVec2};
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

pub struct AssetItem {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub size_bytes: u64,
}

pub struct EditorApp {
    // Engine State
    tree: SceneTree,
    canvas: Canvas,
    input: InputMap,
    time: Time,
    signals: SignalBus,

    // Play/Pause/Stop & Snapshot Isolation
    play_mode: PlayMode,
    baseline_snapshot: Option<String>,

    // Editor Camera (independent from gameplay camera)
    editor_camera_offset: Vec2,
    editor_camera_zoom: f32,
    use_editor_camera: bool,

    // Rendering & Texture
    res_mode: ResolutionMode,
    rgba_scratch: Vec<u8>,
    viewport_texture: Option<egui::TextureHandle>,

    // Hierarchy & Selection
    selected_node: Option<NodeId>,

    // Asset Browser
    asset_dir: PathBuf,
    asset_files: Vec<AssetItem>,
    selected_asset: Option<PathBuf>,

    // Stats & Timing
    last_frame_instant: Instant,
    fps: f32,
    frame_count: u64,
    physics_accumulator: f32,

    // Headless / Automated test flag
    max_frames: Option<u64>,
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

        let mut app = Self {
            tree,
            canvas,
            input: InputMap::new(),
            time: Time::new(),
            signals: SignalBus::new(),

            play_mode: PlayMode::Stopped,
            baseline_snapshot: None,

            editor_camera_offset: Vec2::ZERO,
            editor_camera_zoom: 1.0,
            use_editor_camera: true,

            res_mode,
            rgba_scratch: vec![0u8; cw * ch * 4],
            viewport_texture: None,

            selected_node: None,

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

    fn play(&mut self) {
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

    fn pause(&mut self) {
        match self.play_mode {
            PlayMode::Playing => self.play_mode = PlayMode::Paused,
            PlayMode::Paused => self.play_mode = PlayMode::Playing,
            PlayMode::Stopped => {}
        }
    }

    fn stop(&mut self) {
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
        egui::SidePanel::left("hierarchy")
            .resizable(true)
            .default_width(220.0)
            .show(ctx, |ui| {
                ui.heading("🌳 Hierarchy");
                ui.separator();

                egui::ScrollArea::vertical().show(ui, |ui| {
                    if let Some(root_id) = self.tree.root_id() {
                        render_hierarchy_tree(ui, &self.tree, root_id, 0, &mut self.selected_node);
                    } else {
                        ui.weak("Empty scene tree");
                    }
                });

                if self.selected_node.is_some() {
                    ui.separator();
                    if ui.button("Deselect Node").clicked() {
                        self.selected_node = None;
                    }
                }
            });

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
                            ui.weak("to view and edit properties.");
                        });
                    }
                });
            });

        // --- 5. Viewport (tengah) ---
        egui::CentralPanel::default().show(ctx, |ui| {
            // Viewport status header
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("🖥 Viewport").strong());
                let cam_name = if self.use_editor_camera {
                    "Editor Camera"
                } else {
                    "Gameplay Camera"
                };
                ui.weak(format!(
                    "| Camera: {} | Cam Pos: ({:.0}, {:.0}) | Zoom: {:.2}x | Res: {}x{} (Nearest)",
                    cam_name,
                    self.editor_camera_offset.x,
                    self.editor_camera_offset.y,
                    self.editor_camera_zoom,
                    self.canvas.width,
                    self.canvas.height
                ));
            });
            ui.separator();

            // Render Central Texture fitted to available region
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
                let (rect, response) = ui.allocate_exact_size(display_size, egui::Sense::click_and_drag());
                ui.painter().image(
                    texture.id(),
                    rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );

                // Editor Camera Controls (Pan & Zoom)
                // Pan: Middle click drag OR Alt + Left click drag
                let is_middle_drag = response.dragged_by(egui::PointerButton::Middle);
                let is_alt_drag = ui.input(|i| i.modifiers.alt) && response.dragged_by(egui::PointerButton::Primary);

                if is_middle_drag || is_alt_drag {
                    let delta_px = response.drag_delta();
                    let scale_factor = (canvas_w / display_size.x) / self.editor_camera_zoom;
                    self.editor_camera_offset.x -= delta_px.x * scale_factor;
                    self.editor_camera_offset.y -= delta_px.y * scale_factor;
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

            ui.weak("Controls: Middle-Click Drag (or Alt+Drag) to Pan | Mouse Wheel to Zoom | Nearest Filter");
        });

        // Keep 60 FPS update loop
        ctx.request_repaint();
    }
}

fn render_hierarchy_tree(
    ui: &mut egui::Ui,
    tree: &SceneTree,
    node_id: NodeId,
    depth: usize,
    selected: &mut Option<NodeId>,
) {
    let entry = match tree.get_entry(node_id) {
        Some(e) => e,
        None => return,
    };

    let node_ref = entry.node.borrow();
    let class_name = node_ref
        .as_reflect()
        .map(|r| r.class_name())
        .unwrap_or("Node");

    let icon = match class_name {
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

    if ui.selectable_label(is_selected, label).clicked() {
        *selected = Some(node_id);
    }

    let children = entry.children.clone();
    drop(node_ref);

    for child_id in children {
        render_hierarchy_tree(ui, tree, child_id, depth + 1, selected);
    }
}

fn render_inspector_node(ui: &mut egui::Ui, tree: &mut SceneTree, node_id: NodeId) {
    let entry = match tree.get_entry(node_id) {
        Some(e) => e,
        None => return,
    };

    let name = entry.name.clone();
    let id_num = entry.id.0;
    let node_rc = entry.node.clone();
    let mut local_pos = entry.local_transform.origin;
    let mut local_rot = entry.local_transform.rotation.to_degrees();
    let mut local_scale = entry.local_transform.scale;
    let mut z_index = entry.z_index;
    let mut is_visible = entry.is_visible;

    let class_name = {
        let node_ref = node_rc.borrow();
        node_ref
            .as_reflect()
            .map(|r| r.class_name().to_string())
            .unwrap_or_else(|| "Unknown".to_string())
    };

    ui.horizontal(|ui| {
        ui.heading(&name);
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
            let node_ref = node_rc.borrow();
            if let Some(reflect) = node_ref.as_reflect() {
                let props = reflect.get_properties();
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
                            }
                            PropValue::Shape(ref shape) => match shape {
                                Shape2D::Rect(r) => {
                                    ui.label(format!("Rect({:.0}x{:.0})", r.size.x, r.size.y));
                                }
                                Shape2D::Circle { radius } => {
                                    ui.label(format!("Circle(r={:.0})", radius));
                                }
                            },
                        }
                    });
                }
            } else {
                ui.weak("No reflection properties implemented for this node.");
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

fn create_default_scene() -> SceneTree {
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

    #[test]
    fn test_editor_default_scene() {
        let tree = create_default_scene();
        assert!(tree.root_id().is_some());
        assert!(tree.node_count() >= 7);
    }

    #[test]
    fn test_editor_play_stop_snapshot() {
        let mut app = EditorApp {
            tree: create_default_scene(),
            canvas: Canvas::new(320, 240),
            input: InputMap::new(),
            time: Time::new(),
            signals: SignalBus::new(),
            play_mode: PlayMode::Stopped,
            baseline_snapshot: None,
            editor_camera_offset: Vec2::ZERO,
            editor_camera_zoom: 1.0,
            use_editor_camera: true,
            res_mode: ResolutionMode::Res320x240,
            rgba_scratch: vec![0u8; 320 * 240 * 4],
            viewport_texture: None,
            selected_node: None,
            asset_dir: PathBuf::from("assets"),
            asset_files: Vec::new(),
            selected_asset: None,
            last_frame_instant: Instant::now(),
            fps: 60.0,
            frame_count: 0,
            physics_accumulator: 0.0,
            max_frames: None,
        };

        let baseline_count = app.tree.node_count();
        let root_id = app.tree.root_id().unwrap();
        let player_id = app
            .tree
            .find_node(root_id, "Player")
            .expect("Player node exists");
        let orig_pos = app.tree.get_position(player_id);

        // 1. Play -> snapshot created, mode is Playing
        app.play();
        assert_eq!(app.play_mode, PlayMode::Playing);
        assert!(app.baseline_snapshot.is_some());

        // 2. Simulate movement & mutate during play
        app.tree
            .set_position(player_id, orig_pos + Vec2::new(100.0, 50.0));
        assert_ne!(app.tree.get_position(player_id), orig_pos);

        // 3. Pause
        app.pause();
        assert_eq!(app.play_mode, PlayMode::Paused);

        // 4. Stop -> restored from baseline snapshot
        app.stop();
        assert_eq!(app.play_mode, PlayMode::Stopped);
        assert!(app.baseline_snapshot.is_none());
        assert_eq!(app.tree.node_count(), baseline_count);
        assert_eq!(app.tree.get_position(player_id), orig_pos);
    }

    #[test]
    fn test_editor_resolution_switch() {
        let mut app = EditorApp {
            tree: SceneTree::new(),
            canvas: Canvas::new(320, 240),
            input: InputMap::new(),
            time: Time::new(),
            signals: SignalBus::new(),
            play_mode: PlayMode::Stopped,
            baseline_snapshot: None,
            editor_camera_offset: Vec2::ZERO,
            editor_camera_zoom: 1.0,
            use_editor_camera: true,
            res_mode: ResolutionMode::Res320x240,
            rgba_scratch: vec![0u8; 320 * 240 * 4],
            viewport_texture: None,
            selected_node: None,
            asset_dir: PathBuf::from("assets"),
            asset_files: Vec::new(),
            selected_asset: None,
            last_frame_instant: Instant::now(),
            fps: 60.0,
            frame_count: 0,
            physics_accumulator: 0.0,
            max_frames: None,
        };

        assert_eq!(app.canvas.width, 320);
        assert_eq!(app.canvas.height, 240);

        app.set_resolution(ResolutionMode::Res640x360);
        assert_eq!(app.canvas.width, 640);
        assert_eq!(app.canvas.height, 360);
        assert_eq!(app.rgba_scratch.len(), 640 * 360 * 4);
    }
}
