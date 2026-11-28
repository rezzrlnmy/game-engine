use eframe::egui::{self, Color32, StrokeKind, Vec2 as EguiVec2};
use nodus_engine::prelude::*;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetFilter {
    All,
    Images,
    Scenes,
}

impl AssetFilter {
    pub fn matches(&self, name: &str, is_dir: bool) -> bool {
        if is_dir {
            return true;
        }
        let lower = name.to_lowercase();
        match self {
            AssetFilter::All => true,
            AssetFilter::Images => lower.ends_with(".png"),
            AssetFilter::Scenes => lower.ends_with(".nodus"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DraggedAsset {
    pub path: PathBuf,
    pub name: String,
    pub is_image: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewportMode {
    Mode2D,
    Mode3D,
}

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
    Res800x450,
    Res960x540,
    Res1280x720,
    Res1600x900,
    Res1920x1080,
}

impl ResolutionMode {
    pub const ALL: [ResolutionMode; 7] = [
        ResolutionMode::Res320x240,
        ResolutionMode::Res640x360,
        ResolutionMode::Res800x450,
        ResolutionMode::Res960x540,
        ResolutionMode::Res1280x720,
        ResolutionMode::Res1600x900,
        ResolutionMode::Res1920x1080,
    ];

    pub fn dimensions(&self) -> (usize, usize) {
        match self {
            ResolutionMode::Res320x240 => (320, 240),
            ResolutionMode::Res640x360 => (640, 360),
            ResolutionMode::Res800x450 => (800, 450),
            ResolutionMode::Res960x540 => (960, 540),
            ResolutionMode::Res1280x720 => (1280, 720),
            ResolutionMode::Res1600x900 => (1600, 900),
            ResolutionMode::Res1920x1080 => (1920, 1080),
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            ResolutionMode::Res320x240 => "320 x 240",
            ResolutionMode::Res640x360 => "640 x 360",
            ResolutionMode::Res800x450 => "800 x 450",
            ResolutionMode::Res960x540 => "960 x 540 (qHD)",
            ResolutionMode::Res1280x720 => "1280 x 720 (HD)",
            ResolutionMode::Res1600x900 => "1600 x 900 (HD+)",
            ResolutionMode::Res1920x1080 => "1920 x 1080 (FHD)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GizmoDragMode {
    None,
    TranslateFree,
    TranslateX,
    TranslateY,
    TranslateZ,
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

#[derive(Debug, Clone)]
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
    pub viewport_mode: ViewportMode,
    pub editor_camera_offset: Vec2,
    pub editor_camera_zoom: f32,
    pub editor_cam_3d_target: Vec3,
    pub editor_cam_3d_yaw: f32,
    pub editor_cam_3d_pitch: f32,
    pub editor_cam_3d_distance: f32,
    pub editor_sky: SkySettings,
    pub use_editor_camera: bool,
    pub show_grid_3d: bool,
    pub wireframe_preview: bool,
    pub pixelated_viewport: bool,

    // Rendering & Texture
    pub res_mode: ResolutionMode,
    pub rgba_scratch: Vec<u8>,
    pub viewport_texture: Option<egui::TextureHandle>,

    // Hierarchy & Selection
    pub selected_node: Option<NodeId>,
    pub node_counter: u64,
    pub hierarchy_search: String,

    // Gizmo Interaction
    pub gizmo_mode: GizmoDragMode,
    pub is_dragging_gizmo: bool,

    // File Operations & Dialog
    pub file_dialog_mode: FileDialogMode,
    pub file_dialog_path: String,
    pub current_scene_path: Option<String>,
    pub status_banner: Option<(String, Instant)>,

    // Asset Browser (M4)
    pub asset_dir: PathBuf,
    pub current_asset_dir: PathBuf,
    pub asset_files: Vec<AssetItem>,
    pub selected_asset: Option<PathBuf>,
    pub asset_filter: AssetFilter,
    pub asset_search_query: String,
    pub thumbnail_cache: HashMap<PathBuf, egui::TextureHandle>,
    pub last_asset_check: Instant,
    pub last_dir_mtime: Option<SystemTime>,

    // Drag-and-Drop (M4)
    pub dragged_asset: Option<DraggedAsset>,
    pub is_drag_over_viewport: bool,
    pub is_drag_over_inspector_slot: bool,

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
        apply_editor_theme(&cc.egui_ctx);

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
        let initial_mode = if tree_has_3d_nodes(&tree) {
            ViewportMode::Mode3D
        } else {
            ViewportMode::Mode2D
        };
        let res_mode = if initial_mode == ViewportMode::Mode3D {
            ResolutionMode::Res1280x720
        } else {
            ResolutionMode::Res960x540
        };
        let (cw, ch) = res_mode.dimensions();
        let mut canvas = Canvas::new(cw, ch);
        canvas.clear(Color::DARK_GRAY);

        let mut app = Self {
            tree,
            canvas,
            input: InputMap::new(),
            time: Time::new(),
            signals: SignalBus::new(),
            registry: NodeRegistry::new(),

            play_mode: PlayMode::Stopped,
            baseline_snapshot: None,

            viewport_mode: initial_mode,
            editor_camera_offset: Vec2::ZERO,
            editor_camera_zoom: 1.0,
            editor_cam_3d_target: Vec3::new(0.0, 0.5, 0.0),
            editor_cam_3d_yaw: 0.62,
            editor_cam_3d_pitch: 0.42,
            editor_cam_3d_distance: 10.5,
            editor_sky: SkySettings::default(),
            use_editor_camera: true,
            show_grid_3d: true,
            wireframe_preview: false,
            pixelated_viewport: initial_mode == ViewportMode::Mode2D,

            res_mode,
            rgba_scratch: vec![0u8; cw * ch * 4],
            viewport_texture: None,

            selected_node: None,
            node_counter,
            hierarchy_search: String::new(),

            gizmo_mode: GizmoDragMode::None,
            is_dragging_gizmo: false,

            file_dialog_mode: FileDialogMode::None,
            file_dialog_path: "level.nodus".to_string(),
            current_scene_path: scene_path.map(|s| s.to_string()),
            status_banner: None,

            asset_dir: asset_dir.clone(),
            current_asset_dir: asset_dir.clone(),
            asset_files: Vec::new(),
            selected_asset: None,
            asset_filter: AssetFilter::All,
            asset_search_query: String::new(),
            thumbnail_cache: HashMap::new(),
            last_asset_check: Instant::now(),
            last_dir_mtime: None,

            dragged_asset: None,
            is_drag_over_viewport: false,
            is_drag_over_inspector_slot: false,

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
        if let Ok(entries) = fs::read_dir(&self.current_asset_dir) {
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
        self.last_dir_mtime = fs::metadata(&self.current_asset_dir)
            .and_then(|m| m.modified())
            .ok();
        self.last_asset_check = Instant::now();
        self.thumbnail_cache.retain(|p, _| p.exists());
    }

    pub fn check_auto_refresh_assets(&mut self) {
        if self.last_asset_check.elapsed() > Duration::from_millis(500) {
            self.last_asset_check = Instant::now();
            let cur_mtime = fs::metadata(&self.current_asset_dir)
                .and_then(|m| m.modified())
                .ok();
            let cur_count = fs::read_dir(&self.current_asset_dir)
                .map(|e| e.count())
                .unwrap_or(0);
            if cur_mtime != self.last_dir_mtime || cur_count != self.asset_files.len() {
                self.refresh_assets();
            }
        }
    }

    pub fn navigate_to_asset_dir(&mut self, path: PathBuf) {
        if path.is_dir() && (path.starts_with(&self.asset_dir) || path == self.asset_dir) {
            self.current_asset_dir = path;
            self.selected_asset = None;
            self.refresh_assets();
        }
    }

    pub fn navigate_asset_up(&mut self) {
        if self.current_asset_dir != self.asset_dir {
            if let Some(parent) = self.current_asset_dir.parent() {
                if parent.starts_with(&self.asset_dir) || parent == self.asset_dir {
                    self.current_asset_dir = parent.to_path_buf();
                    self.selected_asset = None;
                    self.refresh_assets();
                }
            }
        }
    }

    pub fn compute_3d_editor_camera(&self) -> CameraState3D {
        let aspect = self.canvas.width as f32 / self.canvas.height.max(1) as f32;
        let cp = self.editor_cam_3d_pitch.clamp(-1.45, 1.45);
        let offset = Vec3::new(
            self.editor_cam_3d_distance * cp.cos() * self.editor_cam_3d_yaw.sin(),
            self.editor_cam_3d_distance * cp.sin(),
            self.editor_cam_3d_distance * cp.cos() * self.editor_cam_3d_yaw.cos(),
        );
        let eye = self.editor_cam_3d_target + offset;
        CameraState3D::from_look_at(
            eye,
            self.editor_cam_3d_target,
            Vec3::UP,
            60.0f32.to_radians(),
            aspect,
            0.1,
            200.0,
        )
    }

    pub fn reset_editor_cameras(&mut self) {
        self.editor_camera_offset = Vec2::ZERO;
        self.editor_camera_zoom = 1.0;
        self.editor_cam_3d_target = Vec3::new(0.0, 0.5, 0.0);
        self.editor_cam_3d_yaw = 0.62;
        self.editor_cam_3d_pitch = 0.42;
        self.editor_cam_3d_distance = 10.5;
    }

    pub fn focus_selected_node(&mut self) {
        let Some(id) = self.selected_node else {
            return;
        };
        if self.viewport_mode == ViewportMode::Mode3D {
            self.editor_cam_3d_target = self.tree.get_global_position_3d(id);
            self.editor_cam_3d_distance = 6.5;
        } else {
            self.editor_camera_offset = self.tree.get_global_position(id);
        }
    }

    pub fn new_scene_2d(&mut self) {
        self.stop();
        self.tree = create_default_scene();
        self.selected_node = None;
        self.current_scene_path = None;
        self.viewport_mode = ViewportMode::Mode2D;
        self.pixelated_viewport = true;
        self.set_status("Created new 2D scene");
    }

    pub fn new_scene_3d(&mut self) {
        self.stop();
        self.tree = create_default_3d_scene();
        self.selected_node = None;
        self.current_scene_path = None;
        self.viewport_mode = ViewportMode::Mode3D;
        self.pixelated_viewport = false;
        self.set_resolution(ResolutionMode::Res1280x720);
        self.reset_editor_cameras();
        self.set_status("Created new 3D scene");
    }

    pub fn add_mesh3d_with_texture(&mut self, texture_path: &Path, world_pos: Vec3) -> NodeId {
        self.node_counter += 1;
        let stem = texture_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Mesh".to_string());
        let name = format!("{}_{}", stem, self.node_counter);
        let path_str = normalize_asset_path(texture_path);

        let mut mesh_node = MeshInstance3D::new(&name, "cube", Color::WHITE);
        mesh_node.set_texture_source(&path_str);
        let parent = self.selected_node.unwrap_or_else(|| {
            self.tree
                .root_id()
                .unwrap_or_else(|| self.tree.set_root(Node3D::new("World3D")))
        });
        let id = self
            .tree
            .add_child(parent, mesh_node)
            .expect("Failed to add textured MeshInstance3D");
        self.tree.set_position_3d(id, world_pos);
        self.tree.update_transforms();
        self.selected_node = Some(id);
        self.set_status(format!(
            "Created textured MeshInstance3D '{}' with '{}'",
            name, path_str
        ));
        id
    }

    pub fn add_sprite2d_with_texture(&mut self, texture_path: &Path, world_pos: Vec2) -> NodeId {
        self.node_counter += 1;
        let stem = texture_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Sprite".to_string());
        let name = format!("{}_{}", stem, self.node_counter);
        let path_str = normalize_asset_path(texture_path);

        let size = if let Ok(tex) = nodus_engine::render::Texture::load_from_file(texture_path) {
            Vec2::new(tex.width as f32, tex.height as f32)
        } else {
            Vec2::new(32.0, 32.0)
        };

        let sprite = Sprite2D::with_texture(&name, size, &path_str);
        let parent = self.selected_node.unwrap_or_else(|| {
            self.tree
                .root_id()
                .unwrap_or_else(|| self.tree.set_root(Node2D::new("World")))
        });
        let id = self
            .tree
            .add_child(parent, sprite)
            .expect("Failed to add textured Sprite2D");
        self.tree.set_position(id, world_pos);
        self.tree.update_transforms();
        self.selected_node = Some(id);
        self.set_status(format!(
            "Created textured Sprite2D '{}' with '{}' at ({:.0}, {:.0})",
            name, path_str, world_pos.x, world_pos.y
        ));
        id
    }

    pub fn assign_texture_to_node(&mut self, node_id: NodeId, texture_path: &Path) -> bool {
        let path_str = normalize_asset_path(texture_path);
        if let Some(entry) = self.tree.get_entry(node_id) {
            let mut node_mut = entry.node.borrow_mut();
            if let Some(reflect) = node_mut.as_reflect_mut() {
                if reflect
                    .set_property("texture_path", PropValue::String(path_str.clone()))
                    .is_ok()
                {
                    let node_name = entry.name.clone();
                    drop(node_mut);
                    self.set_status(format!(
                        "Assigned texture '{}' to node '{}'",
                        path_str, node_name
                    ));
                    return true;
                }
            }
        }
        false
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
            self.tree
                .root_id()
                .unwrap_or_else(|| self.tree.set_root(Node2D::new("World")))
        });
        let id = self
            .tree
            .add_child(parent, sprite)
            .expect("Failed to add Sprite2D");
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
                if is_3d_class(class_name) {
                    self.tree.set_root(Node3D::new("World3D"))
                } else {
                    self.tree.set_root(Node2D::new("World"))
                }
            })
        });
        let id = self.tree.add_child(parent, boxed_node)?;
        if is_3d_class(class_name) {
            self.tree.set_position_3d(id, Vec3::new(0.0, 0.5, 0.0));
            self.viewport_mode = ViewportMode::Mode3D;
        } else {
            self.tree.set_position(id, Vec2::new(100.0, 100.0));
        }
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
        if is_3d_class(class_name) {
            self.tree.set_position_3d(id, Vec3::new(1.0, 0.5, 0.0));
            self.viewport_mode = ViewportMode::Mode3D;
        } else {
            self.tree.set_position(id, Vec2::new(20.0, 20.0));
        }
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
        self.viewport_mode = if tree_has_3d_nodes(&loaded_tree) {
            ViewportMode::Mode3D
        } else {
            ViewportMode::Mode2D
        };
        self.tree = loaded_tree;
        self.selected_node = None;
        self.current_scene_path = Some(path.to_string());
        self.set_status(format!("Loaded scene from '{}'", path));
        Ok(())
    }
}

pub fn apply_editor_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = Color32::from_rgb(24, 27, 33);
    visuals.panel_fill = Color32::from_rgb(29, 33, 40);
    visuals.extreme_bg_color = Color32::from_rgb(18, 20, 25);
    visuals.faint_bg_color = Color32::from_rgb(35, 40, 49);
    visuals.selection.bg_fill = Color32::from_rgb(48, 92, 152);
    visuals.selection.stroke = egui::Stroke::new(1.0, Color32::from_rgb(100, 175, 255));
    visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(35, 39, 48);
    visuals.widgets.noninteractive.bg_stroke =
        egui::Stroke::new(1.0, Color32::from_rgb(54, 60, 74));
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(42, 47, 58);
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, Color32::from_rgb(60, 67, 82));
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(54, 61, 76);
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, Color32::from_rgb(102, 138, 190));
    visuals.widgets.active.bg_fill = Color32::from_rgb(46, 86, 142);

    let rounding = egui::CornerRadius::same(4);
    visuals.window_corner_radius = rounding;
    visuals.widgets.noninteractive.corner_radius = rounding;
    visuals.widgets.inactive.corner_radius = rounding;
    visuals.widgets.hovered.corner_radius = rounding;
    visuals.widgets.active.corner_radius = rounding;

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(7.0, 5.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.window_margin = egui::Margin::same(8);
    ctx.set_style(style);
}

pub fn is_3d_class(class_name: &str) -> bool {
    matches!(
        class_name,
        "Node3D"
            | "MeshInstance3D"
            | "Water3D"
            | "Camera3D"
            | "DirectionalLight3D"
            | "PointLight3D"
            | "CharacterBody3D"
            | "Collider3D"
            | "Area3D"
    )
}

pub fn tree_has_3d_nodes(tree: &SceneTree) -> bool {
    tree.nodes().values().any(|entry| {
        let node_ref = entry.node.borrow();
        node_ref
            .as_reflect()
            .map(|r| is_3d_class(r.class_name()))
            .unwrap_or(false)
    })
}

pub fn duplicate_subtree(
    tree: &mut SceneTree,
    registry: &NodeRegistry,
    target_id: NodeId,
) -> Option<NodeId> {
    let parent_id = tree.get_entry(target_id)?.parent?;
    let is_3d = {
        let entry = tree.get_entry(target_id)?;
        let node_ref = entry.node.borrow();
        node_ref
            .as_reflect()
            .map(|r| is_3d_class(r.class_name()))
            .unwrap_or(false)
    };
    let offset_2d = if is_3d { Vec2::ZERO } else { Vec2::new(16.0, 16.0) };
    let offset_3d = if is_3d { Vec3::new(1.5, 0.0, 0.0) } else { Vec3::ZERO };
    duplicate_subtree_recursive(tree, registry, target_id, parent_id, offset_2d, offset_3d)
}

fn duplicate_subtree_recursive(
    tree: &mut SceneTree,
    registry: &NodeRegistry,
    source_id: NodeId,
    parent_id: NodeId,
    offset_2d: Vec2,
    offset_3d: Vec3,
) -> Option<NodeId> {
    let (class_name, name, props, local_tf, local_tf_3d, z_index, is_visible, children) = {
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
            entry.local_transform_3d,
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
    tree.set_position(new_id, local_tf.origin + offset_2d);
    tree.set_rotation(new_id, local_tf.rotation);
    tree.set_scale(new_id, local_tf.scale);
    tree.set_transform_3d(
        new_id,
        Transform3D::from_prs(
            local_tf_3d.position + offset_3d,
            local_tf_3d.rotation,
            local_tf_3d.scale,
        ),
    );
    if let Some(entry) = tree.get_entry_mut(new_id) {
        entry.z_index = z_index;
        entry.is_visible = is_visible;
    }

    for child_id in children {
        duplicate_subtree_recursive(tree, registry, child_id, new_id, Vec2::ZERO, Vec3::ZERO);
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
        (p - start)
            .length()
            .min((p - egui::pos2(end_x, start.y)).length())
    }
}

fn dist_to_segment_y(p: egui::Pos2, start: egui::Pos2, end_y: f32) -> f32 {
    let min_y = start.y.min(end_y);
    let max_y = start.y.max(end_y);
    if p.y >= min_y - 4.0 && p.y <= max_y + 8.0 {
        (p.x - start.x).abs()
    } else {
        (p - start)
            .length()
            .min((p - egui::pos2(start.x, end_y)).length())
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
                std::process::exit(0);
            }
        }

        // Keyboard Shortcuts
        let wants_kb = ctx.wants_keyboard_input();
        if !wants_kb && ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
            self.delete_selected();
        }
        if !wants_kb && ctx.input(|i| i.key_pressed(egui::Key::F)) {
            self.focus_selected_node();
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
        if self.viewport_mode == ViewportMode::Mode3D {
            self.canvas.clear(Color::DARK_GRAY);
            if self.use_editor_camera || self.play_mode != PlayMode::Playing {
                let cam_3d = self.compute_3d_editor_camera();
                self.canvas.set_camera_3d_override(cam_3d);
            } else {
                self.canvas.clear_camera_3d_override();
            }
            self.canvas.render_3d.wireframe_override = self.wireframe_preview;
            self.canvas.render_3d.directional_lights = vec![DirectionalLight::default()];
            self.canvas.render_3d.point_lights.clear();
            let sky = self.editor_sky;
            self.canvas.draw_sky_3d(&sky);
            if self.show_grid_3d && (self.use_editor_camera || self.play_mode != PlayMode::Playing) {
                self.canvas
                    .draw_grid_3d(12, 1.0, Color::rgb(65, 72, 88), true);
            }
            self.tree
                .draw(&self.input, &self.time, &mut self.signals, &mut self.canvas);
        } else {
            self.canvas.render_3d.wireframe_override = false;
            self.canvas.clear_camera_3d_override();
            self.canvas.clear(Color::DARK_GRAY);
            if self.use_editor_camera || self.play_mode != PlayMode::Playing {
                self.canvas
                    .set_camera_override(self.editor_camera_offset, self.editor_camera_zoom);
            } else {
                self.canvas.clear_camera_override();
            }
            self.tree
                .draw(&self.input, &self.time, &mut self.signals, &mut self.canvas);
        }

        // ==========================================
        // Phase 3: Update Viewport Texture
        // ==========================================
        self.canvas.copy_to_rgba8(&mut self.rgba_scratch);
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [self.canvas.width, self.canvas.height],
            &self.rgba_scratch,
        );
        let texture_options = if self.pixelated_viewport {
            egui::TextureOptions::NEAREST
        } else {
            egui::TextureOptions::LINEAR
        };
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

        // --- 1. Menu Bar & Toolbar ---
        let mut menu_add_class: Option<String> = None;
        egui::TopBottomPanel::top("toolbar")
            .resizable(false)
            .show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    ui.label(
                        egui::RichText::new("NODUS")
                            .strong()
                            .color(Color32::from_rgb(100, 175, 255)),
                    );
                    ui.separator();

                    ui.menu_button("File", |ui| {
                        if ui.button("New 2D Scene").clicked() {
                            self.new_scene_2d();
                            ui.close_menu();
                        }
                        if ui.button("New 3D Scene").clicked() {
                            self.new_scene_3d();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Open Scene...").clicked() {
                            self.file_dialog_mode = FileDialogMode::Open;
                            if self.file_dialog_path.is_empty() {
                                self.file_dialog_path = self
                                    .current_scene_path
                                    .clone()
                                    .unwrap_or_else(|| "level.nodus".to_string());
                            }
                            ui.close_menu();
                        }
                        if ui.button("Save Scene (Ctrl+S)").clicked() {
                            let path = self
                                .current_scene_path
                                .clone()
                                .unwrap_or_else(|| "level.nodus".to_string());
                            let _ = self.save_scene_to_path(&path);
                            ui.close_menu();
                        }
                        if ui.button("Save Scene As...").clicked() {
                            self.file_dialog_mode = FileDialogMode::Save;
                            if self.file_dialog_path.is_empty() {
                                self.file_dialog_path = self
                                    .current_scene_path
                                    .clone()
                                    .unwrap_or_else(|| "level.nodus".to_string());
                            }
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Add", |ui| {
                        ui.label(egui::RichText::new("3D Nodes").small().weak());
                        for cname in [
                            "Node3D",
                            "MeshInstance3D",
                            "Water3D",
                            "Camera3D",
                            "DirectionalLight3D",
                            "PointLight3D",
                            "CharacterBody3D",
                            "Collider3D",
                            "Area3D",
                        ] {
                            if ui.button(cname).clicked() {
                                menu_add_class = Some(cname.to_string());
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        ui.label(egui::RichText::new("2D Nodes").small().weak());
                        for cname in [
                            "Node2D",
                            "Sprite2D",
                            "Camera2D",
                            "CharacterBody2D",
                            "Area2D",
                            "Label",
                            "Timer",
                        ] {
                            if ui.button(cname).clicked() {
                                menu_add_class = Some(cname.to_string());
                                ui.close_menu();
                            }
                        }
                    });

                    ui.menu_button("View", |ui| {
                        ui.menu_button("Resolution", |ui| {
                            for mode in ResolutionMode::ALL {
                                if ui
                                    .selectable_label(self.res_mode == mode, mode.label())
                                    .clicked()
                                {
                                    self.set_resolution(mode);
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.checkbox(&mut self.show_grid_3d, "Show 3D Grid");
                        ui.checkbox(&mut self.wireframe_preview, "Wireframe Preview");
                        ui.checkbox(&mut self.pixelated_viewport, "Pixelated Filtering");
                        ui.checkbox(&mut self.use_editor_camera, "Use Editor Camera");
                        ui.separator();
                        if ui.button("Focus Selected (F)").clicked() {
                            self.focus_selected_node();
                            ui.close_menu();
                        }
                        if ui.button("Reset Camera").clicked() {
                            self.reset_editor_cameras();
                            ui.close_menu();
                        }
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(format!(
                            "{:.0} FPS  |  {} tris  |  {} nodes",
                            self.fps,
                            self.canvas.render_3d.triangles_drawn,
                            self.tree.node_count()
                        ));
                    });
                });

                ui.separator();

                ui.horizontal(|ui| {
                    // Viewport Mode Toggle
                    ui.selectable_value(&mut self.viewport_mode, ViewportMode::Mode2D, "2D");
                    ui.selectable_value(&mut self.viewport_mode, ViewportMode::Mode3D, "3D");
                    ui.separator();

                    // Resolution Dropdown
                    egui::ComboBox::from_id_salt("toolbar_res")
                        .selected_text(self.res_mode.label())
                        .width(135.0)
                        .show_ui(ui, |ui| {
                            for mode in ResolutionMode::ALL {
                                if ui
                                    .selectable_value(&mut self.res_mode, mode, mode.label())
                                    .clicked()
                                {
                                    self.set_resolution(mode);
                                }
                            }
                        });

                    if self.viewport_mode == ViewportMode::Mode3D {
                        ui.separator();
                        ui.toggle_value(&mut self.show_grid_3d, "Grid");
                        ui.toggle_value(&mut self.wireframe_preview, "Wire");
                    }

                    ui.separator();

                    // Transport Controls
                    let is_playing = self.play_mode == PlayMode::Playing;
                    let is_paused = self.play_mode == PlayMode::Paused;
                    let is_stopped = self.play_mode == PlayMode::Stopped;

                    if ui
                        .add_enabled(
                            !is_playing,
                            egui::Button::new(if is_playing { "Playing" } else { "Play" }).fill(
                                if is_playing {
                                    Color32::from_rgb(34, 108, 62)
                                } else {
                                    Color32::from_rgb(44, 50, 62)
                                },
                            ),
                        )
                        .clicked()
                    {
                        self.play();
                    }

                    if ui
                        .add_enabled(
                            !is_stopped,
                            egui::Button::new(if is_paused { "Resume" } else { "Pause" }).fill(
                                if is_paused {
                                    Color32::from_rgb(130, 98, 28)
                                } else {
                                    Color32::from_rgb(44, 50, 62)
                                },
                            ),
                        )
                        .clicked()
                    {
                        self.pause();
                    }

                    if ui
                        .add_enabled(
                            !is_stopped,
                            egui::Button::new("Stop").fill(if !is_stopped {
                                Color32::from_rgb(120, 42, 46)
                            } else {
                                Color32::from_rgb(44, 50, 62)
                            }),
                        )
                        .clicked()
                    {
                        self.stop();
                    }

                    ui.separator();
                    if ui.button("Reset Cam").clicked() {
                        self.reset_editor_cameras();
                    }
                    if ui
                        .add_enabled(self.selected_node.is_some(), egui::Button::new("Focus"))
                        .clicked()
                    {
                        self.focus_selected_node();
                    }

                    if let Some((ref msg, time)) = self.status_banner {
                        if time.elapsed().as_secs() < 4 {
                            ui.separator();
                            ui.colored_label(Color32::from_rgb(120, 200, 255), msg);
                        }
                    }
                });
            });

        if let Some(cname) = menu_add_class {
            self.add_node_by_class(&cname);
        }

        // Auto-refresh asset check
        self.check_auto_refresh_assets();

        // --- 2. Asset Browser (bawah) ---
        let mut asset_browser_nav_dir = None;
        let mut asset_browser_load_scene = None;
        let mut asset_browser_assign_selected = None;
        egui::TopBottomPanel::bottom("asset_browser")
            .resizable(true)
            .default_height(155.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Assets").strong());

                    let is_at_root = self.current_asset_dir == self.asset_dir;
                    if ui
                        .add_enabled(!is_at_root, egui::Button::new("Up"))
                        .on_hover_text("Go to parent directory")
                        .clicked()
                    {
                        self.navigate_asset_up();
                    }

                    ui.weak(format!("{}", self.current_asset_dir.display()));

                    if ui
                        .button("Refresh")
                        .on_hover_text("Refresh folder & reload thumbnails")
                        .clicked()
                    {
                        self.refresh_assets();
                    }

                    ui.separator();
                    ui.selectable_value(&mut self.asset_filter, AssetFilter::All, "All");
                    ui.selectable_value(
                        &mut self.asset_filter,
                        AssetFilter::Images,
                        "Images (.png)",
                    );
                    ui.selectable_value(
                        &mut self.asset_filter,
                        AssetFilter::Scenes,
                        "Scenes (.nodus)",
                    );

                    ui.separator();
                    ui.add(
                        egui::TextEdit::singleline(&mut self.asset_search_query)
                            .hint_text("Filter files...")
                            .desired_width(120.0),
                    );

                    if let Some(ref sel) = self.selected_asset {
                        let ext = sel.extension().and_then(|s| s.to_str()).unwrap_or("");
                        if ext == "nodus" {
                            if ui.button("Open Scene").clicked() {
                                asset_browser_load_scene = Some(sel.display().to_string());
                            }
                        } else if ext == "png" {
                            if let Some(sel_node) = self.selected_node {
                                if ui
                                    .button("Assign to Node")
                                    .on_hover_text("Assign texture to selected node")
                                    .clicked()
                                {
                                    asset_browser_assign_selected = Some((sel_node, sel.clone()));
                                }
                            }
                        }
                    }
                });
                ui.separator();

                egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let filtered_files: Vec<AssetItem> = self
                                .asset_files
                                .iter()
                                .filter(|a| self.asset_filter.matches(&a.name, a.is_dir))
                                .filter(|a| {
                                    if self.asset_search_query.trim().is_empty() {
                                        true
                                    } else {
                                        a.name.to_lowercase().contains(
                                            &self.asset_search_query.trim().to_lowercase(),
                                        )
                                    }
                                })
                                .cloned()
                                .collect();

                            if filtered_files.is_empty() {
                                ui.weak("No matching assets in this folder.");
                            }

                            for asset in filtered_files {
                                let is_selected = self.selected_asset.as_ref() == Some(&asset.path);
                                let is_image = asset.name.to_lowercase().ends_with(".png");

                                let thumb = if is_image {
                                    get_or_load_thumbnail(
                                        ctx,
                                        &mut self.thumbnail_cache,
                                        &asset.path,
                                    )
                                } else {
                                    None
                                };

                                let card_size = egui::vec2(76.0, 88.0);
                                let (rect, response) = ui
                                    .allocate_exact_size(card_size, egui::Sense::click_and_drag());

                                if response.clicked() {
                                    self.selected_asset = Some(asset.path.clone());
                                }
                                if response.double_clicked() {
                                    if asset.is_dir {
                                        asset_browser_nav_dir = Some(asset.path.clone());
                                    } else if asset.name.ends_with(".nodus") {
                                        asset_browser_load_scene =
                                            Some(asset.path.display().to_string());
                                    }
                                }

                                if response.drag_started()
                                    || (response.dragged_by(egui::PointerButton::Primary)
                                        && self.dragged_asset.is_none())
                                {
                                    self.selected_asset = Some(asset.path.clone());
                                    self.dragged_asset = Some(DraggedAsset {
                                        path: asset.path.clone(),
                                        name: asset.name.clone(),
                                        is_image,
                                    });
                                }

                                let is_hovered = response.hovered();
                                let bg_color = if is_selected {
                                    Color32::from_rgb(45, 75, 115)
                                } else if is_hovered {
                                    Color32::from_rgb(50, 55, 65)
                                } else {
                                    Color32::from_rgb(32, 34, 40)
                                };
                                let border_stroke = if is_selected {
                                    egui::Stroke::new(1.5f32, Color32::from_rgb(90, 160, 240))
                                } else if is_hovered {
                                    egui::Stroke::new(1.0f32, Color32::from_rgb(120, 130, 150))
                                } else {
                                    egui::Stroke::new(1.0f32, Color32::from_rgb(48, 50, 58))
                                };

                                let painter = ui.painter_at(rect);
                                painter.rect_filled(rect, 4.0, bg_color);
                                painter.rect_stroke(rect, 4.0, border_stroke, StrokeKind::Outside);

                                let preview_rect = egui::Rect::from_center_size(
                                    egui::pos2(rect.center().x, rect.top() + 28.0),
                                    egui::vec2(44.0, 44.0),
                                );

                                if let Some(ref t) = thumb {
                                    painter.image(
                                        t.id(),
                                        preview_rect,
                                        egui::Rect::from_min_max(
                                            egui::Pos2::ZERO,
                                            egui::pos2(1.0, 1.0),
                                        ),
                                        Color32::WHITE,
                                    );
                                } else {
                                    let (tag_str, tag_col) = if asset.is_dir {
                                        ("DIR", Color32::from_rgb(130, 175, 235))
                                    } else if is_image {
                                        ("PNG", Color32::from_rgb(110, 215, 155))
                                    } else if asset.name.ends_with(".nodus") {
                                        ("SCN", Color32::from_rgb(185, 140, 240))
                                    } else {
                                        ("FILE", Color32::from_rgb(160, 168, 182))
                                    };
                                    painter.text(
                                        preview_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        tag_str,
                                        egui::FontId::monospace(14.0),
                                        tag_col,
                                    );
                                }

                                let label_rect = egui::Rect::from_min_max(
                                    egui::pos2(rect.left() + 2.0, rect.top() + 54.0),
                                    egui::pos2(rect.right() - 2.0, rect.bottom() - 2.0),
                                );
                                let short_name = if asset.name.len() > 11 {
                                    format!("{}...", &asset.name[..9])
                                } else {
                                    asset.name.clone()
                                };
                                painter.text(
                                    egui::pos2(label_rect.center().x, label_rect.top() + 8.0),
                                    egui::Align2::CENTER_CENTER,
                                    short_name,
                                    egui::FontId::proportional(11.0),
                                    Color32::WHITE,
                                );
                                let size_text = if asset.is_dir {
                                    "folder".to_string()
                                } else {
                                    format!("{:.1} KB", asset.size_bytes as f64 / 1024.0)
                                };
                                painter.text(
                                    egui::pos2(label_rect.center().x, label_rect.top() + 22.0),
                                    egui::Align2::CENTER_CENTER,
                                    size_text,
                                    egui::FontId::proportional(9.0),
                                    Color32::GRAY,
                                );

                                response.on_hover_ui(|ui| {
                                    ui.strong(&asset.name);
                                    ui.label(format!("Path: {}", asset.path.display()));
                                    if !asset.is_dir {
                                        ui.label(format!(
                                            "Size: {} bytes ({:.1} KB)",
                                            asset.size_bytes,
                                            asset.size_bytes as f64 / 1024.0
                                        ));
                                        if is_image {
                                            ui.separator();
                                            ui.label(
                                                egui::RichText::new(
                                                    "Drag to Viewport to add node",
                                                )
                                                .color(Color32::from_rgb(100, 220, 120)),
                                            );
                                            ui.label(
                                                egui::RichText::new(
                                                    "Drag to Inspector texture slot to assign",
                                                )
                                                .color(Color32::from_rgb(100, 200, 255)),
                                            );
                                        }
                                    } else {
                                        ui.label("Double click to enter folder");
                                    }
                                });
                            }
                        });
                    });
            });

        if let Some(dir) = asset_browser_nav_dir {
            self.navigate_to_asset_dir(dir);
        }
        if let Some(scene) = asset_browser_load_scene {
            let _ = self.load_scene_from_path(&scene);
        }
        if let Some((node_id, tex_path)) = asset_browser_assign_selected {
            self.assign_texture_to_node(node_id, &tex_path);
        }

        // --- 3. Hierarchy (Left) ---
        let mut hierarchy_action = None;
        egui::SidePanel::left("hierarchy")
            .resizable(true)
            .default_width(245.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Scene Hierarchy").strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(format!("{}", self.tree.node_count()));
                    });
                });
                ui.add(
                    egui::TextEdit::singleline(&mut self.hierarchy_search)
                        .hint_text("Filter nodes...")
                        .desired_width(f32::INFINITY),
                );

                ui.horizontal_wrapped(|ui| {
                    ui.menu_button("+ Add", |ui| {
                        ui.label(egui::RichText::new("3D").small().weak());
                        for cname in [
                            "Node3D",
                            "MeshInstance3D",
                            "Water3D",
                            "Camera3D",
                            "DirectionalLight3D",
                            "PointLight3D",
                            "CharacterBody3D",
                            "Collider3D",
                            "Area3D",
                        ] {
                            if ui.button(cname).clicked() {
                                hierarchy_action = Some(HierarchyAction::AddNode(cname.to_string()));
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        ui.label(egui::RichText::new("2D").small().weak());
                        for cname in [
                            "Node2D",
                            "Sprite2D",
                            "Camera2D",
                            "CharacterBody2D",
                            "Area2D",
                            "Label",
                            "Timer",
                        ] {
                            if ui.button(cname).clicked() {
                                hierarchy_action = Some(HierarchyAction::AddNode(cname.to_string()));
                                ui.close_menu();
                            }
                        }
                    });

                    let has_sel = self.selected_node.is_some();
                    if ui
                        .add_enabled(has_sel, egui::Button::new("Duplicate"))
                        .on_hover_text("Duplicate selected node (Ctrl+D)")
                        .clicked()
                    {
                        if let Some(sel) = self.selected_node {
                            hierarchy_action = Some(HierarchyAction::Duplicate(sel));
                        }
                    }

                    if ui
                        .add_enabled(has_sel, egui::Button::new("Delete"))
                        .on_hover_text("Delete selected node (Del)")
                        .clicked()
                    {
                        if let Some(sel) = self.selected_node {
                            hierarchy_action = Some(HierarchyAction::Delete(sel));
                        }
                    }
                });
                ui.separator();

                let filter_q = self.hierarchy_search.trim().to_lowercase();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if let Some(root_id) = self.tree.root_id() {
                        render_hierarchy_tree(
                            ui,
                            &self.tree,
                            &self.registry,
                            root_id,
                            0,
                            &self.selected_node,
                            &filter_q,
                            &mut hierarchy_action,
                        );
                    } else {
                        ui.weak("Empty scene tree.");
                        if ui.button("Create Root").clicked() {
                            if self.viewport_mode == ViewportMode::Mode3D {
                                self.tree.set_root(Node3D::new("World3D"));
                            } else {
                                self.tree.set_root(Node2D::new("World"));
                            }
                        }
                    }
                });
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

        // --- 4. Inspector (Right) ---
        let mut dropped_texture_to_node = None;
        egui::SidePanel::right("inspector")
            .resizable(true)
            .default_width(290.0)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("Inspector").strong());
                ui.separator();

                egui::ScrollArea::vertical().show(ui, |ui| {
                    if let Some(sel_id) = self.selected_node {
                        render_inspector_node(
                            ui,
                            &mut self.tree,
                            sel_id,
                            &self.dragged_asset,
                            &mut self.thumbnail_cache,
                            &mut dropped_texture_to_node,
                        );
                    } else {
                        ui.add_space(16.0);
                        ui.weak("Select a node in the Hierarchy or click in the Viewport to inspect its properties.");
                    }
                });
            });

        if let Some((node_id, tex_path)) = dropped_texture_to_node {
            self.assign_texture_to_node(node_id, &tex_path);
            self.dragged_asset = None;
        }

        // --- 5. Viewport (tengah) ---
        let mut dropped_viewport_asset: Option<(PathBuf, Vec2)> = None;
        let mut dropped_viewport_asset_3d: Option<(PathBuf, Vec3)> = None;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                let mode_tag = if self.viewport_mode == ViewportMode::Mode3D {
                    "3D"
                } else {
                    "2D"
                };
                ui.label(egui::RichText::new(format!("Viewport ({})", mode_tag)).strong());
                let cam_name = if self.use_editor_camera {
                    "Editor"
                } else {
                    "Gameplay"
                };
                if self.viewport_mode == ViewportMode::Mode3D {
                    ui.weak(format!(
                        "{} Cam | Target ({:.1}, {:.1}, {:.1}) | Dist {:.1} | {}x{}",
                        cam_name,
                        self.editor_cam_3d_target.x,
                        self.editor_cam_3d_target.y,
                        self.editor_cam_3d_target.z,
                        self.editor_cam_3d_distance,
                        self.canvas.width,
                        self.canvas.height
                    ));
                } else {
                    ui.weak(format!(
                        "{} Cam | Pos ({:.0}, {:.0}) | {:.2}x | {}x{}",
                        cam_name,
                        self.editor_camera_offset.x,
                        self.editor_camera_offset.y,
                        self.editor_camera_zoom,
                        self.canvas.width,
                        self.canvas.height
                    ));
                }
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

                let pointer_pos = ctx
                    .input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()));
                let is_pointer_over_viewport =
                    pointer_pos.map(|p| rect.contains(p)).unwrap_or(false);
                let just_released = ctx.input(|i| i.pointer.any_released());

                // Asset Drag-and-Drop to Viewport
                if let Some(ref dragged) = self.dragged_asset {
                    if dragged.is_image && is_pointer_over_viewport {
                        if let Some(pos) = pointer_pos {
                            let world_pos = egui_to_world(pos);
                            let preview_box =
                                egui::Rect::from_center_size(pos, egui::vec2(44.0, 44.0));
                            painter.rect_filled(
                                preview_box,
                                4.0,
                                Color32::from_rgba_premultiplied(40, 180, 240, 60),
                            );
                            painter.rect_stroke(
                                preview_box,
                                4.0,
                                egui::Stroke::new(2.0f32, Color32::from_rgb(0, 210, 255)),
                                StrokeKind::Outside,
                            );

                            if let Some(thumb) = self.thumbnail_cache.get(&dragged.path) {
                                painter.image(
                                    thumb.id(),
                                    preview_box.shrink(4.0),
                                    egui::Rect::from_min_max(
                                        egui::Pos2::ZERO,
                                        egui::pos2(1.0, 1.0),
                                    ),
                                    Color32::from_rgba_premultiplied(255, 255, 255, 220),
                                );
                            }

                            painter.text(
                                pos + egui::vec2(0.0, -28.0),
                                egui::Align2::CENTER_CENTER,
                                format!(
                                    "+ Add Sprite2D @ ({:.0}, {:.0})",
                                    world_pos.x, world_pos.y
                                ),
                                egui::FontId::monospace(12.0),
                                Color32::from_rgb(0, 230, 255),
                            );

                            if just_released {
                                if self.viewport_mode == ViewportMode::Mode3D {
                                    let u = (pos.x - rect.left()) / rect.width();
                                    let v = (pos.y - rect.top()) / rect.height();
                                    let screen_pt = Vec2::new(u * canvas_w, v * canvas_h);
                                    let world_3d = self
                                        .canvas
                                        .screen_to_ray_3d(screen_pt)
                                        .and_then(|ray| {
                                            ray.intersect_plane(Vec3::ZERO, Vec3::UP)
                                                .map(|t| ray.point_at(t))
                                        })
                                        .unwrap_or(self.editor_cam_3d_target);
                                    dropped_viewport_asset_3d = Some((
                                        dragged.path.clone(),
                                        Vec3::new(world_3d.x, 0.5, world_3d.z),
                                    ));
                                } else {
                                    dropped_viewport_asset =
                                        Some((dragged.path.clone(), world_pos));
                                }
                            }
                        }
                    }
                }

                if self.dragged_asset.is_none() && self.viewport_mode == ViewportMode::Mode3D {
                    let project_egui_3d = |wp: Vec3| -> Option<egui::Pos2> {
                        let (cp, ndc_z) = self.canvas.project_3d_to_screen(wp)?;
                        if ndc_z < 0.0 || ndc_z > 1.0 {
                            return None;
                        }
                        Some(egui::pos2(
                            rect.left() + (cp.x / canvas_w) * rect.width(),
                            rect.top() + (cp.y / canvas_h) * rect.height(),
                        ))
                    };
                    let egui_to_canvas_3d = |egui_pos: egui::Pos2| -> Vec2 {
                        Vec2::new(
                            ((egui_pos.x - rect.left()) / rect.width()) * canvas_w,
                            ((egui_pos.y - rect.top()) / rect.height()) * canvas_h,
                        )
                    };

                    // Draw 3D Gizmo handles for selected 3D node
                    let mut gizmo_handles: Option<(egui::Pos2, Option<egui::Pos2>, Option<egui::Pos2>, Option<egui::Pos2>)> = None;
                    if let Some(sel_id) = self.selected_node {
                        let sel_is_3d = self
                            .tree
                            .get_entry(sel_id)
                            .map(|e| {
                                e.node
                                    .borrow()
                                    .as_reflect()
                                    .map(|r| is_3d_class(r.class_name()))
                                    .unwrap_or(false)
                            })
                            .unwrap_or(false);
                        if sel_is_3d {
                            let wp = self.tree.get_global_position_3d(sel_id);
                            if let Some(origin_s) = project_egui_3d(wp) {
                                let px_end = project_egui_3d(wp + Vec3::RIGHT * 1.4);
                                let py_end = project_egui_3d(wp + Vec3::UP * 1.4);
                                let pz_end = project_egui_3d(wp + Vec3::BACK * 1.4);

                                if let Some(xe) = px_end {
                                    painter.line_segment(
                                        [origin_s, xe],
                                        egui::Stroke::new(2.5f32, Color32::from_rgb(240, 70, 70)),
                                    );
                                    painter.circle_filled(xe, 5.0, Color32::from_rgb(240, 70, 70));
                                }
                                if let Some(ye) = py_end {
                                    painter.line_segment(
                                        [origin_s, ye],
                                        egui::Stroke::new(2.5f32, Color32::from_rgb(70, 225, 95)),
                                    );
                                    painter.circle_filled(ye, 5.0, Color32::from_rgb(70, 225, 95));
                                }
                                if let Some(ze) = pz_end {
                                    painter.line_segment(
                                        [origin_s, ze],
                                        egui::Stroke::new(2.5f32, Color32::from_rgb(80, 145, 245)),
                                    );
                                    painter.circle_filled(ze, 5.0, Color32::from_rgb(80, 145, 245));
                                }
                                painter.circle_filled(origin_s, 6.0, Color32::from_rgb(255, 220, 45));
                                gizmo_handles = Some((origin_s, px_end, py_end, pz_end));
                            }
                        }
                    }

                    // 3D Camera Orbit (Right-drag or Alt+Left-drag) & Pan (Middle-drag)
                    let is_orbit = response.dragged_by(egui::PointerButton::Secondary)
                        || (ui.input(|i| i.modifiers.alt)
                            && response.dragged_by(egui::PointerButton::Primary));
                    let is_pan = response.dragged_by(egui::PointerButton::Middle);

                    if is_orbit {
                        let d = response.drag_delta();
                        self.editor_cam_3d_yaw -= d.x * 0.008;
                        self.editor_cam_3d_pitch =
                            (self.editor_cam_3d_pitch + d.y * 0.008).clamp(-1.45, 1.45);
                    } else if is_pan {
                        let d = response.drag_delta();
                        let cam = self.compute_3d_editor_camera();
                        let right = Vec3::new(cam.view.cols[0][0], cam.view.cols[1][0], cam.view.cols[2][0]);
                        let up = Vec3::new(cam.view.cols[0][1], cam.view.cols[1][1], cam.view.cols[2][1]);
                        let pan_scale = self.editor_cam_3d_distance * 0.0022;
                        self.editor_cam_3d_target -= right * (d.x * pan_scale);
                        self.editor_cam_3d_target += up * (d.y * pan_scale);
                    } else {
                        let pointer_pos = ctx.input(|i| i.pointer.interact_pos());
                        let just_pressed = ctx.input(|i| i.pointer.primary_pressed());
                        if let Some(pos) = pointer_pos {
                            if rect.contains(pos) && just_pressed {
                                let mut hit_gizmo = false;
                                if let Some((_orig, px, py, pz)) = gizmo_handles {
                                    if px.map(|p| (p - pos).length() <= 10.0).unwrap_or(false) {
                                        self.gizmo_mode = GizmoDragMode::TranslateX;
                                        self.is_dragging_gizmo = true;
                                        hit_gizmo = true;
                                    } else if py.map(|p| (p - pos).length() <= 10.0).unwrap_or(false) {
                                        self.gizmo_mode = GizmoDragMode::TranslateY;
                                        self.is_dragging_gizmo = true;
                                        hit_gizmo = true;
                                    } else if pz.map(|p| (p - pos).length() <= 10.0).unwrap_or(false) {
                                        self.gizmo_mode = GizmoDragMode::TranslateZ;
                                        self.is_dragging_gizmo = true;
                                        hit_gizmo = true;
                                    }
                                }
                                if !hit_gizmo {
                                    if let Some(ray) = self.canvas.screen_to_ray_3d(egui_to_canvas_3d(pos)) {
                                        self.selected_node = find_node_at_ray_3d(&self.tree, ray);
                                        if self.selected_node.is_some() {
                                            self.gizmo_mode = GizmoDragMode::TranslateFree;
                                            self.is_dragging_gizmo = true;
                                        }
                                    }
                                }
                            }
                        }

                        if self.is_dragging_gizmo && response.dragged_by(egui::PointerButton::Primary) {
                            if let Some(sel_id) = self.selected_node {
                                let d = response.drag_delta();
                                let move_scale = self.editor_cam_3d_distance * 0.0025;
                                let cam = self.compute_3d_editor_camera();
                                let right = Vec3::new(cam.view.cols[0][0], 0.0, cam.view.cols[2][0]).normalized();
                                let fwd = Vec3::new(-cam.view.cols[0][2], 0.0, -cam.view.cols[2][2]).normalized();
                                let delta_3d = match self.gizmo_mode {
                                    GizmoDragMode::TranslateX => Vec3::new(d.x * move_scale, 0.0, 0.0),
                                    GizmoDragMode::TranslateY => Vec3::new(0.0, -d.y * move_scale, 0.0),
                                    GizmoDragMode::TranslateZ => Vec3::new(0.0, 0.0, d.x * move_scale),
                                    _ => right * (d.x * move_scale) - fwd * (d.y * move_scale),
                                };
                                let cur = self.tree.get_position_3d(sel_id);
                                self.tree.set_position_3d(sel_id, cur + delta_3d);
                                self.tree.update_transforms();
                            }
                        }
                        if ctx.input(|i| i.pointer.any_released()) {
                            self.is_dragging_gizmo = false;
                            self.gizmo_mode = GizmoDragMode::None;
                        }
                    }

                    if response.hovered() {
                        let scroll_y = ui.input(|i| i.raw_scroll_delta.y);
                        if scroll_y > 0.0 {
                            self.editor_cam_3d_distance = (self.editor_cam_3d_distance * 0.88).clamp(1.5, 80.0);
                        } else if scroll_y < 0.0 {
                            self.editor_cam_3d_distance = (self.editor_cam_3d_distance / 0.88).clamp(1.5, 80.0);
                        }
                    }
                } else if self.dragged_asset.is_none() {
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
                }

                // Zoom: Mouse wheel scroll over viewport (2D mode)
                if self.viewport_mode == ViewportMode::Mode2D && response.hovered() {
                    let scroll_y = ui.input(|i| i.raw_scroll_delta.y);
                    if scroll_y > 0.0 {
                        self.editor_camera_zoom = (self.editor_camera_zoom * 1.15).clamp(0.1, 10.0);
                    } else if scroll_y < 0.0 {
                        self.editor_camera_zoom = (self.editor_camera_zoom / 1.15).clamp(0.1, 10.0);
                    }
                }
            }

            if self.viewport_mode == ViewportMode::Mode3D {
                ui.weak(
                    "3D Controls: Left-Click Select/Drag | Drag R/G/B Handles for X/Y/Z Axis | Right-Drag Orbit | Middle-Drag Pan | Wheel Zoom",
                );
            } else {
                ui.weak(
                    "Controls: Left-Click to Select/Drag Object | Drag Red/Green Arrow for Axis Lock | Middle-Click Drag to Pan | Mouse Wheel to Zoom",
                );
            }
        });

        if let Some((dropped_path, world_pos)) = dropped_viewport_asset {
            self.add_sprite2d_with_texture(&dropped_path, world_pos);
            self.dragged_asset = None;
        }
        if let Some((dropped_path, world_pos_3d)) = dropped_viewport_asset_3d {
            self.add_mesh3d_with_texture(&dropped_path, world_pos_3d);
            self.dragged_asset = None;
        }

        // --- File Operations GUI Modal Window ---
        if self.file_dialog_mode != FileDialogMode::None {
            let is_save = self.file_dialog_mode == FileDialogMode::Save;
            let title = if is_save {
                "Save Scene (.nodus)"
            } else {
                "Open Scene (.nodus)"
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
                            if ui.button("Save").clicked() {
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
                        } else if ui.button("Open").clicked() {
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

        // --- Floating Drag Preview & DND Cleanup ---
        if let Some(ref dragged) = self.dragged_asset {
            if let Some(pointer_pos) =
                ctx.input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()))
            {
                egui::Area::new(egui::Id::new("floating_drag_asset_preview"))
                    .order(egui::Order::Tooltip)
                    .fixed_pos(pointer_pos + egui::vec2(16.0, 16.0))
                    .interactable(false)
                    .show(ctx, |ui| {
                        egui::Frame::popup(ui.style())
                            .fill(Color32::from_rgba_premultiplied(24, 26, 32, 235))
                            .stroke(egui::Stroke::new(1.5f32, Color32::from_rgb(0, 210, 255)))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if dragged.is_image {
                                        if let Some(thumb) = self.thumbnail_cache.get(&dragged.path)
                                        {
                                            ui.image((thumb.id(), egui::vec2(24.0, 24.0)));
                                        } else {
                                            ui.label("[PNG]");
                                        }
                                    } else {
                                        ui.label("[FILE]");
                                    }
                                    ui.vertical(|ui| {
                                        ui.strong(&dragged.name);
                                        ui.weak("Drop into Viewport or Inspector");
                                    });
                                });
                            });
                    });
            }
        }

        if ctx.input(|i| i.pointer.any_released()) {
            self.dragged_asset = None;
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
    filter_q: &str,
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

    let matches_filter = filter_q.is_empty()
        || entry.name.to_lowercase().contains(filter_q)
        || class_name.to_lowercase().contains(filter_q);

    if matches_filter {
        let dot_color = match class_name.as_str() {
            "Camera2D" | "Camera3D" => Color32::from_rgb(190, 130, 240),
            "CharacterBody2D" | "CharacterBody3D" => Color32::from_rgb(90, 175, 250),
            "Sprite2D" | "MeshInstance3D" => Color32::from_rgb(100, 210, 145),
            "Water3D" => Color32::from_rgb(70, 195, 245),
            "DirectionalLight3D" | "PointLight3D" => Color32::from_rgb(245, 200, 85),
            "Collider3D" | "Area2D" | "Area3D" => Color32::from_rgb(235, 135, 85),
            _ => Color32::from_rgb(150, 160, 175),
        };

        let is_selected = *selected == Some(node_id);
        let response = ui.horizontal(|ui| {
            ui.add_space((depth * 12) as f32);
            let (dot_rect, _) =
                ui.allocate_exact_size(egui::vec2(8.0, 14.0), egui::Sense::hover());
            ui.painter().circle_filled(dot_rect.center(), 3.2, dot_color);
            let resp = ui.selectable_label(is_selected, &entry.name);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(&class_name)
                        .small()
                        .color(Color32::from_rgb(120, 130, 148)),
                );
            });
            resp
        }).inner;

        if response.clicked() {
            *action = Some(HierarchyAction::Select(node_id));
        }

        response.context_menu(|ui| {
            ui.menu_button("Add Child", |ui| {
                for cname in registry.registered_classes() {
                    if ui.button(&cname).clicked() {
                        *action = Some(HierarchyAction::AddChild(node_id, cname));
                        ui.close_menu();
                    }
                }
            });
            if ui.button("Duplicate").clicked() {
                *action = Some(HierarchyAction::Duplicate(node_id));
                ui.close_menu();
            }
            if ui.button("Delete").clicked() {
                *action = Some(HierarchyAction::Delete(node_id));
                ui.close_menu();
            }
        });
    }

    let children = entry.children.clone();
    for child_id in children {
        render_hierarchy_tree(
            ui,
            tree,
            registry,
            child_id,
            depth + 1,
            selected,
            filter_q,
            action,
        );
    }
}

fn render_inspector_node(
    ui: &mut egui::Ui,
    tree: &mut SceneTree,
    node_id: NodeId,
    dragged_asset: &Option<DraggedAsset>,
    thumbnail_cache: &mut HashMap<PathBuf, egui::TextureHandle>,
    dropped_texture: &mut Option<(NodeId, PathBuf)>,
) {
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
    let mut local_pos_3d = entry.local_transform_3d.position;
    let mut local_rot_3d = Vec3::new(
        entry.local_transform_3d.rotation.x.to_degrees(),
        entry.local_transform_3d.rotation.y.to_degrees(),
        entry.local_transform_3d.rotation.z.to_degrees(),
    );
    let mut local_scale_3d = entry.local_transform_3d.scale;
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
            if is_3d_class(&class_name) {
                ui.horizontal(|ui| {
                    ui.label("Pos X");
                    let cx = ui.add(egui::DragValue::new(&mut local_pos_3d.x).speed(0.05)).changed();
                    ui.label("Y");
                    let cy = ui.add(egui::DragValue::new(&mut local_pos_3d.y).speed(0.05)).changed();
                    ui.label("Z");
                    let cz = ui.add(egui::DragValue::new(&mut local_pos_3d.z).speed(0.05)).changed();
                    if cx || cy || cz {
                        tree.set_position_3d(node_id, local_pos_3d);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Rot X");
                    let rx = ui.add(egui::DragValue::new(&mut local_rot_3d.x).speed(1.0)).changed();
                    ui.label("Y");
                    let ry = ui.add(egui::DragValue::new(&mut local_rot_3d.y).speed(1.0)).changed();
                    ui.label("Z");
                    let rz = ui.add(egui::DragValue::new(&mut local_rot_3d.z).speed(1.0)).changed();
                    if rx || ry || rz {
                        tree.set_rotation_3d(
                            node_id,
                            Vec3::new(
                                local_rot_3d.x.to_radians(),
                                local_rot_3d.y.to_radians(),
                                local_rot_3d.z.to_radians(),
                            ),
                        );
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Scale X");
                    let sx = ui.add(egui::DragValue::new(&mut local_scale_3d.x).speed(0.05)).changed();
                    ui.label("Y");
                    let sy = ui.add(egui::DragValue::new(&mut local_scale_3d.y).speed(0.05)).changed();
                    ui.label("Z");
                    let sz = ui.add(egui::DragValue::new(&mut local_scale_3d.z).speed(0.05)).changed();
                    if sx || sy || sz {
                        tree.set_scale_3d(node_id, local_scale_3d);
                    }
                });
            } else {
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
            }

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
                if prop_name == "texture_path" {
                    let current_path = prop_val.as_string().unwrap_or("").to_string();
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Texture Slot").strong());
                            if !current_path.is_empty()
                                && ui
                                    .button("Clear")
                                    .on_hover_text("Clear texture from this node")
                                    .clicked()
                            {
                                props_to_set.push((
                                    "texture_path".to_string(),
                                    PropValue::String("".to_string()),
                                ));
                            }
                        });

                        // Current texture preview & info
                        if !current_path.is_empty() {
                            ui.horizontal(|ui| {
                                let p = Path::new(&current_path);
                                if let Some(thumb) =
                                    get_or_load_thumbnail(ui.ctx(), thumbnail_cache, p)
                                {
                                    ui.image((thumb.id(), egui::vec2(32.0, 32.0)));
                                } else {
                                    ui.label("[TEX]");
                                }
                                ui.vertical(|ui| {
                                    let fname = p
                                        .file_name()
                                        .map(|n| n.to_string_lossy().to_string())
                                        .unwrap_or_else(|| current_path.clone());
                                    ui.label(egui::RichText::new(fname).strong());
                                    ui.weak(&current_path);
                                });
                            });
                        }

                        // Texture Drop Slot Box
                        let slot_width = ui.available_width().max(160.0);
                        let slot_size = egui::vec2(slot_width, 36.0);
                        let (slot_rect, _) =
                            ui.allocate_exact_size(slot_size, egui::Sense::hover());

                        let pointer_pos = ui
                            .input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()));
                        let is_hovered =
                            pointer_pos.map(|p| slot_rect.contains(p)).unwrap_or(false);
                        let has_drag = dragged_asset.as_ref().map(|d| d.is_image).unwrap_or(false);
                        let is_drop_active = is_hovered && has_drag;

                        let (bg, stroke_color) = if is_drop_active {
                            (
                                Color32::from_rgb(25, 65, 45),
                                Color32::from_rgb(50, 230, 130),
                            )
                        } else if has_drag {
                            (
                                Color32::from_rgb(25, 45, 65),
                                Color32::from_rgb(0, 180, 240),
                            )
                        } else if is_hovered {
                            (
                                Color32::from_rgb(42, 45, 52),
                                Color32::from_rgb(100, 110, 130),
                            )
                        } else {
                            (Color32::from_rgb(28, 30, 36), Color32::from_rgb(55, 58, 68))
                        };

                        let painter = ui.painter_at(slot_rect);
                        painter.rect_filled(slot_rect, 4.0, bg);
                        painter.rect_stroke(
                            slot_rect,
                            4.0,
                            egui::Stroke::new(
                                if is_drop_active { 2.0f32 } else { 1.0f32 },
                                stroke_color,
                            ),
                            StrokeKind::Outside,
                        );

                        let msg = if is_drop_active {
                            "Drop to assign texture"
                        } else if has_drag {
                            "Drop PNG here to assign"
                        } else if current_path.is_empty() {
                            "Drop PNG here from Assets"
                        } else {
                            "Drop new PNG here to replace"
                        };

                        painter.text(
                            slot_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            msg,
                            egui::FontId::proportional(11.0),
                            if is_drop_active {
                                Color32::from_rgb(100, 255, 160)
                            } else {
                                Color32::from_rgb(180, 190, 205)
                            },
                        );

                        // Check if drop occurred on this slot
                        if is_drop_active && ui.input(|i| i.pointer.any_released()) {
                            if let Some(ref dragged) = dragged_asset {
                                *dropped_texture = Some((node_id, dragged.path.clone()));
                            }
                        }

                        // Path text input
                        let mut manual_path = current_path.clone();
                        ui.horizontal(|ui| {
                            ui.label("Path:");
                            if ui.text_edit_singleline(&mut manual_path).changed() {
                                props_to_set.push((
                                    "texture_path".to_string(),
                                    PropValue::String(manual_path),
                                ));
                            }
                        });
                        if class_name == "MeshInstance3D" {
                            ui.horizontal_wrapped(|ui| {
                                for (lbl, proc_id) in [
                                    ("Stone", "proc:stone"),
                                    ("Crate", "proc:crate"),
                                    ("Moss", "proc:moss"),
                                    ("Checker", "proc:checker"),
                                    ("Lava", "proc:lava"),
                                    ("Crystal", "proc:crystal"),
                                    ("Water", "proc:water"),
                                ] {
                                    if ui.small_button(lbl).clicked() {
                                        props_to_set.push((
                                            "texture_path".to_string(),
                                            PropValue::String(proc_id.to_string()),
                                        ));
                                    }
                                }
                            });
                        }
                    });
                    continue;
                }

                if prop_name == "mesh_type" && class_name == "MeshInstance3D" {
                    let mut cur_mesh = prop_val.as_string().unwrap_or("cube").to_string();
                    ui.horizontal(|ui| {
                        ui.label("mesh_type:");
                        egui::ComboBox::from_id_salt("mesh_type_combo")
                            .selected_text(&cur_mesh)
                            .show_ui(ui, |ui| {
                                for preset in [
                                    "cube", "sphere", "plane", "cylinder", "cone", "pyramid",
                                    "torus", "capsule",
                                ] {
                                    if ui.selectable_label(cur_mesh == preset, preset).clicked() {
                                        props_to_set.push((
                                            "mesh_type".to_string(),
                                            PropValue::String(preset.to_string()),
                                        ));
                                    }
                                }
                            });
                        if ui.text_edit_singleline(&mut cur_mesh).changed() {
                            props_to_set
                                .push(("mesh_type".to_string(), PropValue::String(cur_mesh)));
                        }
                    });
                    continue;
                }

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
                                props_to_set.push((prop_name.to_string(), PropValue::String(s)));
                            }
                        }
                        PropValue::Vec2(mut v) => {
                            ui.label("X");
                            let cx = ui.add(egui::DragValue::new(&mut v.x).speed(0.1)).changed();
                            ui.label("Y");
                            let cy = ui.add(egui::DragValue::new(&mut v.y).speed(0.1)).changed();
                            if cx || cy {
                                props_to_set.push((prop_name.to_string(), PropValue::Vec2(v)));
                            }
                        }
                        PropValue::Vec3(mut v) => {
                            ui.label("X");
                            let cx = ui.add(egui::DragValue::new(&mut v.x).speed(0.1)).changed();
                            ui.label("Y");
                            let cy = ui.add(egui::DragValue::new(&mut v.y).speed(0.1)).changed();
                            ui.label("Z");
                            let cz = ui.add(egui::DragValue::new(&mut v.z).speed(0.1)).changed();
                            if cx || cy || cz {
                                props_to_set.push((prop_name.to_string(), PropValue::Vec3(v)));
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
                        PropValue::Shape3D(shape) => match shape {
                            Shape3D::Box { mut half_extents } => {
                                ui.label("HX");
                                let cx = ui.add(egui::DragValue::new(&mut half_extents.x).speed(0.05)).changed();
                                ui.label("HY");
                                let cy = ui.add(egui::DragValue::new(&mut half_extents.y).speed(0.05)).changed();
                                ui.label("HZ");
                                let cz = ui.add(egui::DragValue::new(&mut half_extents.z).speed(0.05)).changed();
                                if cx || cy || cz {
                                    props_to_set.push((
                                        prop_name.to_string(),
                                        PropValue::Shape3D(Shape3D::Box { half_extents }),
                                    ));
                                }
                            }
                            Shape3D::Sphere { mut radius } => {
                                ui.label("R");
                                if ui.add(egui::DragValue::new(&mut radius).speed(0.05)).changed() {
                                    props_to_set.push((
                                        prop_name.to_string(),
                                        PropValue::Shape3D(Shape3D::Sphere { radius }),
                                    ));
                                }
                            }
                            Shape3D::Capsule {
                                mut radius,
                                mut height,
                            } => {
                                ui.label("R");
                                let cr = ui.add(egui::DragValue::new(&mut radius).speed(0.05)).changed();
                                ui.label("H");
                                let ch = ui.add(egui::DragValue::new(&mut height).speed(0.05)).changed();
                                if cr || ch {
                                    props_to_set.push((
                                        prop_name.to_string(),
                                        PropValue::Shape3D(Shape3D::Capsule { radius, height }),
                                    ));
                                }
                            }
                        },
                    }
                });
            }
        });

    // Check if dragged image was dropped anywhere on the Inspector panel for this Sprite2D or MeshInstance3D
    if dropped_texture.is_none()
        && (class_name == "Sprite2D" || class_name == "MeshInstance3D")
        && ui.input(|i| i.pointer.any_released())
    {
        if let Some(pos) = ui.input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()))
        {
            if ui.min_rect().contains(pos) {
                if let Some(ref dragged) = dragged_asset {
                    if dragged.is_image {
                        *dropped_texture = Some((node_id, dragged.path.clone()));
                    }
                }
            }
        }
    }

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

pub fn get_node_world_aabb_3d(tree: &SceneTree, node_id: NodeId) -> Option<Aabb3D> {
    let entry = tree.get_entry(node_id)?;
    if !entry.is_visible {
        return None;
    }
    let pos = entry.global_matrix_3d.translation();
    let scale = entry.local_transform_3d.scale.abs();
    let node_ref = entry.node.borrow();
    let reflect = node_ref.as_reflect()?;
    if !is_3d_class(reflect.class_name()) {
        return None;
    }
    match reflect.class_name() {
        "MeshInstance3D" => {
            let mesh_type = reflect
                .get_property("mesh_type")
                .and_then(|v| v.as_string().map(|s| s.to_string()))
                .unwrap_or_else(|| "cube".to_string());
            let base_half = if mesh_type == "plane" {
                Vec3::new(2.0, 0.15, 2.0)
            } else {
                Vec3::splat(0.6)
            };
            Some(Aabb3D::from_center_half_extents(
                pos,
                base_half.mul_elem(scale.max(Vec3::splat(0.2))),
            ))
        }
        "Water3D" => {
            let size = reflect
                .get_property("size")
                .and_then(|v| v.as_vec3())
                .unwrap_or(Vec3::new(10.0, 1.5, 10.0));
            Some(Aabb3D::from_center_half_extents(pos, size * 0.5))
        }
        "CharacterBody3D" | "Collider3D" | "Area3D" => {
            if let Some(PropValue::Shape3D(s)) = reflect.get_property("shape") {
                Some(s.bounding_aabb(pos))
            } else {
                Some(Aabb3D::from_center_half_extents(pos, Vec3::splat(0.5)))
            }
        }
        _ => Some(Aabb3D::from_center_half_extents(pos, Vec3::splat(0.4))),
    }
}

pub fn find_node_at_ray_3d(tree: &SceneTree, ray: Ray3D) -> Option<NodeId> {
    let mut best: Option<(NodeId, f32)> = None;
    for id in tree.get_tree_order() {
        if let Some(aabb) = get_node_world_aabb_3d(tree, id) {
            if let Some((t, _)) = ray.intersect_aabb(&aabb) {
                if best.map(|(_, bt)| t < bt).unwrap_or(true) {
                    best = Some((id, t));
                }
            }
        }
    }
    best.map(|(id, _)| id)
}

pub fn create_default_3d_scene() -> SceneTree {
    let mut tree = SceneTree::new();
    let root_id = tree.set_root(Node3D::new("World3D"));

    let sun = DirectionalLight3D::new("Sun");
    tree.add_child(root_id, sun);

    let mut torch = PointLight3D::new("TorchLight");
    torch.color = Color::rgb(255, 190, 100);
    torch.intensity = 1.8;
    torch.range = 14.0;
    let torch_id = tree.add_child(root_id, torch).unwrap();
    tree.set_position_3d(torch_id, Vec3::new(2.5, 2.5, 2.5));

    let mut floor = MeshInstance3D::new("Floor", "plane", Color::WHITE);
    floor.set_texture_source("proc:moss");
    floor.material.uv_scale = Vec2::new(4.0, 4.0);
    let floor_id = tree.add_child(root_id, floor).unwrap();
    tree.set_scale_3d(floor_id, Vec3::new(3.0, 1.0, 3.0));

    let mut crate_node = MeshInstance3D::new("StoneCrate", "cube", Color::rgb(230, 215, 195));
    crate_node.set_texture_source("proc:crate");
    let crate_id = tree.add_child(root_id, crate_node).unwrap();
    tree.set_position_3d(crate_id, Vec3::new(0.0, 0.5, 0.0));

    let orb = MeshInstance3D::new("CrystalOrb", "sphere", Color::rgb(85, 220, 255));
    let orb_id = tree.add_child(root_id, orb).unwrap();
    tree.set_position_3d(orb_id, Vec3::new(-2.2, 0.85, 1.0));

    let pyramid = MeshInstance3D::new("GoldenPyramid", "pyramid", Color::rgb(240, 180, 75));
    let pyr_id = tree.add_child(root_id, pyramid).unwrap();
    tree.set_position_3d(pyr_id, Vec3::new(2.2, 0.6, -1.0));

    let water = Water3D::new("LagoonPond", Vec3::new(5.5, 0.4, 5.5));
    let water_id = tree.add_child(root_id, water).unwrap();
    tree.set_position_3d(water_id, Vec3::new(0.0, 0.12, 3.8));

    let mut cam = Camera3D::new("GameplayCamera3D");
    cam.use_look_at = true;
    cam.look_at_target = Vec3::new(0.0, 0.6, 0.0);
    let cam_id = tree.add_child(root_id, cam).unwrap();
    tree.set_position_3d(cam_id, Vec3::new(0.0, 3.2, 7.2));

    tree.update_transforms();
    tree
}

pub fn normalize_asset_path(path: &Path) -> String {
    let s = path.to_string_lossy().to_string();
    if let Some(stripped) = s.strip_prefix("./") {
        stripped.to_string()
    } else {
        s
    }
}

pub fn get_or_load_thumbnail(
    ctx: &egui::Context,
    thumbnail_cache: &mut HashMap<PathBuf, egui::TextureHandle>,
    path: &Path,
) -> Option<egui::TextureHandle> {
    if let Some(handle) = thumbnail_cache.get(path) {
        return Some(handle.clone());
    }

    if let Ok(tex) = nodus_engine::render::Texture::load_from_file(path) {
        let mut rgba = Vec::with_capacity(tex.width * tex.height * 4);
        for &p in &tex.pixels {
            let a = ((p >> 24) & 0xFF) as u8;
            let r = ((p >> 16) & 0xFF) as u8;
            let g = ((p >> 8) & 0xFF) as u8;
            let b = (p & 0xFF) as u8;
            rgba.push(r);
            rgba.push(g);
            rgba.push(b);
            rgba.push(a);
        }
        let color_image = egui::ColorImage::from_rgba_unmultiplied([tex.width, tex.height], &rgba);
        let name = format!("thumb_{}", path.display());
        let handle = ctx.load_texture(name, color_image, egui::TextureOptions::NEAREST);
        thumbnail_cache.insert(path.to_path_buf(), handle.clone());
        Some(handle)
    } else {
        None
    }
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
            viewport_mode: ViewportMode::Mode2D,
            editor_camera_offset: Vec2::ZERO,
            editor_camera_zoom: 1.0,
            editor_cam_3d_target: Vec3::new(0.0, 0.5, 0.0),
            editor_cam_3d_yaw: 0.62,
            editor_cam_3d_pitch: 0.42,
            editor_cam_3d_distance: 10.5,
            editor_sky: SkySettings::default(),
            use_editor_camera: true,
            show_grid_3d: true,
            wireframe_preview: false,
            pixelated_viewport: true,
            res_mode: ResolutionMode::Res320x240,
            rgba_scratch: vec![0u8; 320 * 240 * 4],
            viewport_texture: None,
            selected_node: None,
            node_counter: 100,
            hierarchy_search: String::new(),
            gizmo_mode: GizmoDragMode::None,
            is_dragging_gizmo: false,
            file_dialog_mode: FileDialogMode::None,
            file_dialog_path: "level.nodus".to_string(),
            current_scene_path: None,
            status_banner: None,
            asset_dir: PathBuf::from("assets"),
            current_asset_dir: PathBuf::from("assets"),
            asset_files: Vec::new(),
            selected_asset: None,
            asset_filter: AssetFilter::All,
            asset_search_query: String::new(),
            thumbnail_cache: HashMap::new(),
            last_asset_check: Instant::now(),
            last_dir_mtime: None,
            dragged_asset: None,
            is_drag_over_viewport: false,
            is_drag_over_inspector_slot: false,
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
            let reflect = node_mut
                .as_reflect_mut()
                .expect("Sprite2D implements ReflectNode");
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
            reflect
                .set_property("size", PropValue::Vec2(target_size))
                .unwrap();
            reflect
                .set_property("color", PropValue::Color(target_color))
                .unwrap();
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

    #[test]
    fn test_m4_asset_browser_refresh_and_filter() {
        let mut app = create_test_app();
        ensure_asset_dir(&app.asset_dir);

        // Create a temporary PNG file in assets
        let temp_png = app.asset_dir.join("test_m4_icon.png");
        {
            let img = image::RgbaImage::new(8, 8);
            let _ = img.save(&temp_png);
        }

        // Create a temporary non-png file in assets
        let temp_txt = app.asset_dir.join("test_m4_notes.txt");
        let _ = fs::write(&temp_txt, "test notes");

        // Refresh assets
        app.refresh_assets();

        let has_png = app.asset_files.iter().any(|a| a.name == "test_m4_icon.png");
        let has_txt = app
            .asset_files
            .iter()
            .any(|a| a.name == "test_m4_notes.txt");
        assert!(has_png, "New PNG appears in Asset Browser");
        assert!(has_txt, "New text file appears in Asset Browser");

        // Test filter: Images only
        app.asset_filter = AssetFilter::Images;
        let images: Vec<_> = app
            .asset_files
            .iter()
            .filter(|a| app.asset_filter.matches(&a.name, a.is_dir))
            .collect();
        assert!(images.iter().any(|a| a.name == "test_m4_icon.png"));
        assert!(!images.iter().any(|a| a.name == "test_m4_notes.txt"));

        // Clean up temporary files
        let _ = fs::remove_file(&temp_png);
        let _ = fs::remove_file(&temp_txt);
        app.refresh_assets();
        assert!(!app.asset_files.iter().any(|a| a.name == "test_m4_icon.png"));
    }

    #[test]
    fn test_m4_drag_and_drop_to_viewport_and_save_scene() {
        let mut app = create_test_app();
        ensure_asset_dir(&app.asset_dir);
        let player_png = app.asset_dir.join("player_icon.png");
        assert!(player_png.exists(), "Sample player_icon.png exists");

        let initial_count = app.tree.node_count();
        let drop_pos = Vec2::new(175.0, 95.0);

        // 1. Simulate Drag PNG to Viewport
        let new_id = app.add_sprite2d_with_texture(&player_png, drop_pos);
        assert_eq!(app.tree.node_count(), initial_count + 1);
        assert_eq!(app.selected_node, Some(new_id));
        assert_eq!(app.tree.get_position(new_id), drop_pos);

        // 2. Verify Sprite2D has texture loaded and dimensions matching PNG
        {
            let entry = app.tree.get_entry(new_id).unwrap();
            let node_ref = entry.node.borrow();
            let sprite = node_ref
                .as_any()
                .downcast_ref::<Sprite2D>()
                .expect("Is Sprite2D");
            assert!(sprite.texture.is_some(), "Texture must be loaded");
            assert_eq!(sprite.size, Vec2::new(16.0, 16.0));
            assert_eq!(
                sprite.texture_path,
                Some("assets/player_icon.png".to_string())
            );
        }

        // 3. Save scene to JSON .nodus
        let test_scene_path = "target/m4_test_drag_drop.nodus";
        app.save_scene_to_path(test_scene_path)
            .expect("Save scene succeeds");
        assert!(Path::new(test_scene_path).exists());

        // Verify JSON content
        let json_str = fs::read_to_string(test_scene_path).expect("Read saved JSON");
        assert!(
            json_str.contains("assets/player_icon.png"),
            "JSON contains texture_path"
        );
        assert!(
            json_str.contains("Sprite2D"),
            "JSON contains Sprite2D class"
        );

        // 4. Open saved scene in fresh app -> textured sprite restored
        let mut loaded_app = create_test_app();
        loaded_app
            .load_scene_from_path(test_scene_path)
            .expect("Load scene succeeds");
        assert_eq!(loaded_app.tree.node_count(), app.tree.node_count());

        let restored_node = loaded_app
            .tree
            .nodes()
            .values()
            .find(|e| e.name.starts_with("player_icon_"))
            .expect("Restored sprite node exists");

        assert_eq!(restored_node.local_transform.origin, drop_pos);

        let node_ref = restored_node.node.borrow();
        let reflect = node_ref.as_reflect().unwrap();
        assert_eq!(
            reflect.get_property("texture_path"),
            Some(PropValue::String("assets/player_icon.png".to_string()))
        );

        let _ = fs::remove_file(test_scene_path);
    }

    #[test]
    fn test_m4_drag_and_drop_to_inspector_slot_replaces_texture() {
        let mut app = create_test_app();
        ensure_asset_dir(&app.asset_dir);
        let player_png = app.asset_dir.join("player_icon.png");

        // Create a blank Sprite2D
        let sprite_id = app.add_sprite2d_node();
        {
            let entry = app.tree.get_entry(sprite_id).unwrap();
            let node_ref = entry.node.borrow();
            let sprite = node_ref.as_any().downcast_ref::<Sprite2D>().unwrap();
            assert!(sprite.texture_path.is_none() || sprite.texture_path.as_deref() == Some(""));
            assert!(sprite.texture.is_none());
        }

        // Drag PNG to Inspector texture slot -> assigns texture
        let success = app.assign_texture_to_node(sprite_id, &player_png);
        assert!(success, "Texture assigned to node successfully");

        // Verify node has updated texture_path and texture loaded
        {
            let entry = app.tree.get_entry(sprite_id).unwrap();
            let node_ref = entry.node.borrow();
            let sprite = node_ref.as_any().downcast_ref::<Sprite2D>().unwrap();
            assert_eq!(
                sprite.texture_path,
                Some("assets/player_icon.png".to_string())
            );
            assert!(sprite.texture.is_some(), "Texture loaded into sprite");
        }
    }

    #[test]
    fn test_m4_subfolder_navigation() {
        let mut app = create_test_app();
        let sub = app.asset_dir.join("m4_test_sub");
        let _ = fs::create_dir_all(&sub);
        let sub_file = sub.join("sub_item.png");
        {
            let img = image::RgbaImage::new(4, 4);
            let _ = img.save(&sub_file);
        }

        // Navigate into subfolder
        app.navigate_to_asset_dir(sub.clone());
        assert_eq!(app.current_asset_dir, sub);
        assert!(app.asset_files.iter().any(|a| a.name == "sub_item.png"));

        // Navigate up back to assets root
        app.navigate_asset_up();
        assert_eq!(app.current_asset_dir, app.asset_dir);

        // Clean up
        let _ = fs::remove_file(&sub_file);
        let _ = fs::remove_dir(&sub);
    }

    #[test]
    fn test_m6_editor_3d_scene_and_camera_isolation() {
        let mut app = create_test_app();
        app.new_scene_3d();
        assert_eq!(app.viewport_mode, ViewportMode::Mode3D);
        assert!(tree_has_3d_nodes(&app.tree));

        let root_id = app.tree.root_id().unwrap();
        let cam_id = app
            .tree
            .find_node(root_id, "GameplayCamera3D")
            .expect("GameplayCamera3D exists");
        let orig_cam_pos = app.tree.get_position_3d(cam_id);

        // Orbit editor 3D camera & render via override
        app.editor_cam_3d_yaw = 1.4;
        app.editor_cam_3d_distance = 16.0;
        let editor_cam = app.compute_3d_editor_camera();
        app.canvas.set_camera_3d_override(editor_cam);
        app.canvas.draw_sky_3d(&app.editor_sky);
        app.tree
            .draw(&app.input, &app.time, &mut app.signals, &mut app.canvas);

        assert!(app.canvas.render_3d.triangles_drawn > 0);
        // GameplayCamera3D must remain untouched by editor orbit
        assert_eq!(app.tree.get_position_3d(cam_id), orig_cam_pos);
    }

    #[test]
    fn test_m6_editor_3d_add_duplicate_and_save_load() {
        let mut app = create_test_app();
        app.new_scene_3d();
        let initial_count = app.tree.node_count();

        let mesh_id = app
            .add_node_by_class("MeshInstance3D")
            .expect("Add MeshInstance3D");
        app.tree.set_position_3d(mesh_id, Vec3::new(3.0, 1.25, -2.0));
        let dup_id = app.duplicate_node(mesh_id).expect("Duplicate 3D node");
        assert_eq!(app.tree.node_count(), initial_count + 2);
        assert_eq!(app.tree.get_position_3d(dup_id), Vec3::new(4.5, 1.25, -2.0));

        // Verify Water3D and new HD resolution modes
        for mode in [
            ResolutionMode::Res800x450,
            ResolutionMode::Res960x540,
            ResolutionMode::Res1280x720,
            ResolutionMode::Res1600x900,
            ResolutionMode::Res1920x1080,
        ] {
            app.set_resolution(mode);
            let (ew, eh) = mode.dimensions();
            assert_eq!(app.canvas.width, ew);
            assert_eq!(app.canvas.height, eh);
            assert_eq!(app.canvas.depth_buffer.len(), ew * eh);
        }

        let water_id = app.add_node_by_class("Water3D").expect("Add Water3D");
        assert!(app.tree.get_entry(water_id).is_some());

        let temp_path = "target/m6_test_scene_3d.nodus";
        app.save_scene_to_path(temp_path).expect("Save 3D scene");
        assert!(Path::new(temp_path).exists());

        let mut loaded_app = create_test_app();
        loaded_app
            .load_scene_from_path(temp_path)
            .expect("Load 3D scene");
        assert_eq!(loaded_app.viewport_mode, ViewportMode::Mode3D);
        assert_eq!(loaded_app.tree.node_count(), app.tree.node_count());

        let _ = fs::remove_file(temp_path);
    }
}
