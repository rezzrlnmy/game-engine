use nodus_engine::prelude::*;
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

struct TestPlayer {
    name: String,
    process_ticks: u32,
    ready_called: bool,
}

impl TestPlayer {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            process_ticks: 0,
            ready_called: false,
        }
    }
}

impl Node for TestPlayer {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    fn ready(&mut self, _ctx: &mut NodeContext) {
        self.ready_called = true;
    }

    fn process(&mut self, _ctx: &mut NodeContext, _delta: f32) {
        self.process_ticks += 1;
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[test]
fn test_vec2_math() {
    let a = Vec2::new(3.0, 4.0);
    assert_eq!(a.length(), 5.0);
    assert_eq!(a.normalized(), Vec2::new(0.6, 0.8));

    let b = Vec2::new(1.0, 2.0);
    assert_eq!(a + b, Vec2::new(4.0, 6.0));
    assert_eq!(a - b, Vec2::new(2.0, 2.0));
    assert_eq!(a * 2.0, Vec2::new(6.0, 8.0));
}

#[test]
fn test_rect2_collision() {
    let r1 = Rect2::from_xywh(0.0, 0.0, 10.0, 10.0);
    let r2 = Rect2::from_xywh(5.0, 5.0, 10.0, 10.0);
    let r3 = Rect2::from_xywh(20.0, 20.0, 10.0, 10.0);

    assert!(r1.intersects(&r2));
    assert!(!r1.intersects(&r3));

    let (normal, depth) = r1.collision_normal_and_depth(&r2).unwrap();
    assert!(depth > 0.0);
    assert!(normal == Vec2::LEFT || normal == Vec2::UP);
}

#[test]
fn test_transform_hierarchy() {
    let mut tree = SceneTree::new();

    let root_id = tree.set_root(Node2D::new("Root"));
    tree.set_position(root_id, Vec2::new(100.0, 50.0));

    let child_id = tree.add_child(root_id, Node2D::new("Child")).unwrap();
    tree.set_position(child_id, Vec2::new(20.0, 10.0));

    tree.update_transforms();

    assert_eq!(tree.get_position(child_id), Vec2::new(20.0, 10.0));
    assert_eq!(tree.get_global_position(child_id), Vec2::new(120.0, 60.0));
}

#[test]
fn test_node_path_resolution() {
    let mut tree = SceneTree::new();
    let root_id = tree.set_root(Node2D::new("Root"));
    let player_id = tree.add_child(root_id, Node2D::new("Player")).unwrap();
    let camera_id = tree.add_child(player_id, Camera2D::new("Camera")).unwrap();
    let hud_id = tree.add_child(root_id, Label::new("HUD", "Score: 0")).unwrap();

    // From Camera: go to parent Player
    assert_eq!(tree.find_node(camera_id, ".."), Some(player_id));
    // From Root: find Player/Camera
    assert_eq!(tree.find_node(root_id, "Player/Camera"), Some(camera_id));
    // From Camera: find sibling HUD via ../../HUD
    assert_eq!(tree.find_node(camera_id, "../../HUD"), Some(hud_id));
    // Absolute path
    assert_eq!(tree.find_node(camera_id, "/root/Player"), Some(player_id));
}

#[test]
fn test_lifecycle_and_signals() {
    let mut app = App::new("Test", 320, 240, EngineMode::Headless);
    app.max_frames = Some(5);

    let signal_received = Rc::new(RefCell::new(0));
    let signal_clone = signal_received.clone();

    app.signals.connect("score_up", move |args| {
        if let Some(SignalArg::Int(val)) = args.first() {
            *signal_clone.borrow_mut() += *val;
        }
    });

    let root = app.set_root(Node2D::new("Main"));
    let _player_id = app.add_child(root, TestPlayer::new("Player")).unwrap();

    app.signals.emit("score_up", &[SignalArg::Int(100)]);
    assert_eq!(*signal_received.borrow(), 100);

    // Run 5 frames of headless simulation
    app.run().unwrap();

    assert_eq!(app.time.frame_count(), 5);
}

#[test]
fn test_character_body_move_and_slide() {
    let mut body = CharacterBody2D::new(
        "Player",
        Shape2D::Rect(Rect2::from_xywh(-8.0, -8.0, 16.0, 16.0)),
    );
    body.velocity = Vec2::new(100.0, 200.0); // moving down-right towards a floor

    let obstacles = vec![(
        Vec2::new(0.0, 50.0),
        Shape2D::Rect(Rect2::from_xywh(-100.0, 0.0, 200.0, 20.0)), // Floor at y=50
    )];

    let mut tree = SceneTree::new();
    let root = tree.set_root(Node2D::new("World"));
    let body_id = tree.add_child(root, Node2D::new("BodyHolder")).unwrap();
    tree.set_position(body_id, Vec2::new(0.0, 40.0));

    let input = InputMap::new();
    let time = Time::new();
    let mut signals = SignalBus::new();

    let mut ctx = NodeContext {
        current_id: body_id,
        tree: &mut tree,
        input: &input,
        time: &time,
        signals: &mut signals,
    };

    body.move_and_slide(&mut ctx, &obstacles);

    // Body should collide with floor and set is_on_floor = true
    assert!(body.is_on_floor);
    // Vertical velocity should have been resolved/stopped
    assert!(body.velocity.y <= 0.01);
}

#[test]
fn test_scene_serialization_roundtrip() {
    let mut tree = SceneTree::new();
    let root_id = tree.set_root(Node2D::new("Root"));
    tree.set_position(root_id, Vec2::new(10.0, 20.0));
    tree.set_rotation(root_id, 0.5);
    tree.set_scale(root_id, Vec2::new(1.5, 1.5));
    tree.set_z_index(root_id, 1);

    let mut sprite = Sprite2D::new(
        "PlayerSprite",
        Vec2::new(64.0, 48.0),
        Color::rgba(255, 100, 50, 200),
    );
    sprite.offset = Vec2::new(2.0, -3.0);
    sprite.centered = false;
    let sprite_id = tree.add_child(root_id, sprite).unwrap();
    tree.set_position(sprite_id, Vec2::new(50.0, 100.0));

    let mut camera = Camera2D::new("Camera");
    camera.zoom = 2.5;
    camera.smoothing_enabled = true;
    camera.smoothing_speed = 8.0;
    camera.is_current = true;
    let camera_id = tree.add_child(sprite_id, camera).unwrap();
    tree.set_position(camera_id, Vec2::new(0.0, 5.0));

    let mut area = Area2D::new(
        "HurtBox",
        Shape2D::Rect(Rect2::from_xywh(-12.0, -12.0, 24.0, 24.0)),
    );
    area.debug_draw = true;
    area.debug_color = Color::rgba(200, 50, 50, 180);
    let area_id = tree.add_child(root_id, area).unwrap();
    tree.set_position(area_id, Vec2::new(120.0, 80.0));

    let json_orig = SceneSerializer::save_to_string(&tree).expect("Failed to serialize tree");

    let restored_tree =
        SceneSerializer::load_from_string(&json_orig).expect("Failed to deserialize tree");
    let json_restored =
        SceneSerializer::save_to_string(&restored_tree).expect("Failed to re-serialize tree");

    assert_eq!(
        json_orig, json_restored,
        "Serialized JSONs must match exactly"
    );

    // Verify node entries & properties
    assert_eq!(restored_tree.root_id(), Some(root_id));
    assert_eq!(restored_tree.node_count(), 4);

    let restored_root = restored_tree.get_entry(root_id).unwrap();
    assert_eq!(restored_root.name, "Root");
    assert_eq!(restored_root.local_transform.origin, Vec2::new(10.0, 20.0));
    assert_eq!(restored_root.local_transform.rotation, 0.5);
    assert_eq!(restored_root.local_transform.scale, Vec2::new(1.5, 1.5));
    assert_eq!(restored_root.z_index, 1);
    assert_eq!(restored_root.children, vec![sprite_id, area_id]);

    let restored_sprite_entry = restored_tree.get_entry(sprite_id).unwrap();
    assert_eq!(restored_sprite_entry.name, "PlayerSprite");
    assert_eq!(restored_sprite_entry.parent, Some(root_id));
    assert_eq!(restored_sprite_entry.children, vec![camera_id]);
    assert_eq!(
        restored_sprite_entry.local_transform.origin,
        Vec2::new(50.0, 100.0)
    );
    let sprite_reflect = restored_sprite_entry.node.borrow();
    let sprite_ref = sprite_reflect.as_reflect().unwrap();
    assert_eq!(
        sprite_ref.get_property("size"),
        Some(PropValue::Vec2(Vec2::new(64.0, 48.0)))
    );
    assert_eq!(
        sprite_ref.get_property("color"),
        Some(PropValue::Color(Color::rgba(255, 100, 50, 200)))
    );
    assert_eq!(
        sprite_ref.get_property("offset"),
        Some(PropValue::Vec2(Vec2::new(2.0, -3.0)))
    );
    assert_eq!(
        sprite_ref.get_property("centered"),
        Some(PropValue::Bool(false))
    );

    let restored_cam_entry = restored_tree.get_entry(camera_id).unwrap();
    assert_eq!(restored_cam_entry.parent, Some(sprite_id));
    let cam_reflect = restored_cam_entry.node.borrow();
    let cam_ref = cam_reflect.as_reflect().unwrap();
    assert_eq!(cam_ref.get_property("zoom"), Some(PropValue::Float(2.5)));
    assert_eq!(
        cam_ref.get_property("smoothing_enabled"),
        Some(PropValue::Bool(true))
    );
    assert_eq!(
        cam_ref.get_property("smoothing_speed"),
        Some(PropValue::Float(8.0))
    );
    assert_eq!(
        cam_ref.get_property("is_current"),
        Some(PropValue::Bool(true))
    );

    let restored_area_entry = restored_tree.get_entry(area_id).unwrap();
    assert_eq!(restored_area_entry.parent, Some(root_id));
    let area_reflect = restored_area_entry.node.borrow();
    let area_ref = area_reflect.as_reflect().unwrap();
    assert_eq!(
        area_ref.get_property("shape"),
        Some(PropValue::Shape(Shape2D::Rect(Rect2::from_xywh(
            -12.0, -12.0, 24.0, 24.0
        ))))
    );
    assert_eq!(
        area_ref.get_property("debug_draw"),
        Some(PropValue::Bool(true))
    );
    assert_eq!(
        area_ref.get_property("debug_color"),
        Some(PropValue::Color(Color::rgba(200, 50, 50, 180)))
    );
}

#[test]
fn test_texture_loading_and_blitting() {
    // 1. Create a 16x16 Texture with 4 8x8 quadrants:
    // Top-Left: Solid Red (255, 0, 0, 255)
    // Top-Right: Transparent (0, 0, 0, 0)
    // Bottom-Left: Semi-transparent Blue (0, 0, 255, 128)
    // Bottom-Right: Solid Green (0, 255, 0, 255)
    let width = 16;
    let height = 16;
    let mut pixels = vec![0u32; width * height];
    for y in 0..height {
        for x in 0..width {
            let idx = y * width + x;
            let color = match (x < 8, y < 8) {
                (true, true) => Color::rgba(255, 0, 0, 255),      // Top-Left
                (false, true) => Color::rgba(0, 0, 0, 0),          // Top-Right
                (true, false) => Color::rgba(0, 0, 255, 128),     // Bottom-Left
                (false, false) => Color::rgba(0, 255, 0, 255),    // Bottom-Right
            };
            pixels[idx] = ((color.a as u32) << 24)
                | ((color.r as u32) << 16)
                | ((color.g as u32) << 8)
                | (color.b as u32);
        }
    }
    let orig_tex = Texture::new(width, height, pixels);

    // 2. Encode to PNG bytes and reload via Texture::from_png_bytes
    let png_bytes = orig_tex.to_png_bytes().expect("PNG encoding failed");
    assert!(!png_bytes.is_empty());
    let loaded_tex = Texture::from_png_bytes(&png_bytes).expect("PNG decoding failed");
    assert_eq!(loaded_tex.width, 16);
    assert_eq!(loaded_tex.height, 16);

    // 3. Render onto a 32x32 white canvas at (4, 4)
    let mut canvas = Canvas::new(32, 32);
    canvas.clear(Color::WHITE);
    canvas.draw_texture(
        &loaded_tex,
        Rect2::from_xywh(4.0, 4.0, 16.0, 16.0),
        None,
        Color::WHITE,
    );

    // Verify background untouched
    assert_eq!(canvas.get_pixel(0, 0), Color::WHITE);
    assert_eq!(canvas.get_pixel(31, 31), Color::WHITE);

    // Verify Top-Left solid Red at (4 + 2, 4 + 2) = (6, 6)
    assert_eq!(canvas.get_pixel(6, 6), Color::rgb(255, 0, 0));

    // Verify Top-Right transparent at (4 + 10, 4 + 2) = (14, 6) is unchanged white
    assert_eq!(canvas.get_pixel(14, 6), Color::WHITE);

    // Verify Bottom-Left alpha blended Blue (0, 0, 255, 128) over White
    let expected_blend = Color::rgba(0, 0, 255, 128).blend(Color::WHITE);
    assert_eq!(canvas.get_pixel(6, 14), expected_blend);

    // Verify Bottom-Right solid Green at (4 + 10, 4 + 10) = (14, 14)
    assert_eq!(canvas.get_pixel(14, 14), Color::rgb(0, 255, 0));
}

#[test]
fn test_play_stop_snapshot_validation() {
    // Pre-validasi Play/Stop (risiko Hermes #2):
    // Serialize SceneTree ke JSON in-memory -> simulasi physics 300 frame + hapus node -> restore dari JSON -> assert semua properti + struktur tree identik dengan baseline.
    let mut tree = SceneTree::new();
    let root_id = tree.set_root(Node2D::new("World"));

    let mut player = CharacterBody2D::new(
        "Player",
        Shape2D::Rect(Rect2::from_xywh(-8.0, -8.0, 16.0, 16.0)),
    );
    player.velocity = Vec2::new(10.0, 20.0);
    player.debug_draw = true;
    let player_id = tree.add_child(root_id, player).unwrap();
    tree.set_position(player_id, Vec2::new(50.0, 50.0));

    let mut camera = Camera2D::new("PlayerCamera");
    camera.zoom = 1.5;
    let _cam_id = tree.add_child(player_id, camera).unwrap();

    let coin = Sprite2D::new("CoinItem", Vec2::new(16.0, 16.0), Color::YELLOW);
    let coin_id = tree.add_child(root_id, coin).unwrap();
    tree.set_position(coin_id, Vec2::new(80.0, 80.0));

    let timer = Timer::new("SpawnTimer", 3.0);
    let _timer_id = tree.add_child(root_id, timer).unwrap();

    // 1. Snapshot baseline scene to JSON
    let baseline_json = SceneSerializer::save_to_string(&tree).expect("Save baseline failed");
    let baseline_node_count = tree.node_count();

    // 2. Simulate physics for 300 frames & mutate tree during play
    let input = InputMap::new();
    let mut time = Time::new();
    let mut signals = SignalBus::new();

    for frame in 0..300 {
        time.update();
        // Move player around dynamically
        let current_pos = tree.get_position(player_id);
        tree.set_position(
            player_id,
            current_pos + Vec2::new(1.0, 0.5),
        );
        tree.physics_process(&input, &time, &mut signals, 0.01667);

        // At frame 100, delete the coin node
        if frame == 100 {
            tree.queue_free(coin_id);
        }
    }
    tree.flush_deferred();

    // 3. Confirm active tree was mutated and coin is gone
    assert_eq!(tree.node_count(), baseline_node_count - 1);
    assert!(tree.get_entry(coin_id).is_none());
    assert_ne!(tree.get_position(player_id), Vec2::new(50.0, 50.0));

    // 4. Stop / Restore from baseline snapshot
    let restored_tree =
        SceneSerializer::load_from_string(&baseline_json).expect("Restore snapshot failed");
    let restored_json =
        SceneSerializer::save_to_string(&restored_tree).expect("Serialize restored failed");

    // 5. Assert 100% identity with baseline
    assert_eq!(
        restored_json, baseline_json,
        "Restored scene JSON must be identical to baseline snapshot"
    );
    assert_eq!(restored_tree.node_count(), baseline_node_count);
    assert!(
        restored_tree.get_entry(coin_id).is_some(),
        "Deleted node must be restored"
    );
    assert_eq!(
        restored_tree.get_position(player_id),
        Vec2::new(50.0, 50.0),
        "Player position must return to baseline"
    );
}

#[test]
fn test_editor_camera_isolation() {
    // Acceptance M2: pan/zoom editor tidak memengaruhi kamera gameplay
    let mut tree = SceneTree::new();
    let root_id = tree.set_root(Node2D::new("World"));

    let mut cam = Camera2D::new("GameplayCamera");
    cam.zoom = 2.0;
    let cam_id = tree.add_child(root_id, cam).unwrap();
    tree.set_position(cam_id, Vec2::new(100.0, 50.0));

    let mut canvas = Canvas::new(320, 240);
    let input = InputMap::new();
    let time = Time::new();
    let mut signals = SignalBus::new();

    // 1. In gameplay mode (no override), Camera2D sets canvas camera to (100, 50) and zoom 2.0
    canvas.clear_camera_override();
    tree.draw(&input, &time, &mut signals, &mut canvas);
    assert_eq!(canvas.camera_offset, Vec2::new(100.0, 50.0));
    assert_eq!(canvas.camera_zoom, 2.0);

    // 2. In editor mode with editor camera (pan to 400, 300; zoom 0.5)
    let editor_cam_offset = Vec2::new(400.0, 300.0);
    let editor_cam_zoom = 0.5;
    canvas.set_camera_override(editor_cam_offset, editor_cam_zoom);

    tree.draw(&input, &time, &mut signals, &mut canvas);

    // Canvas should reflect editor camera
    assert_eq!(canvas.camera_offset, editor_cam_offset);
    assert_eq!(canvas.camera_zoom, editor_cam_zoom);

    // Crucially: GameplayCamera node in the scene tree remains 100% untouched
    let entry = tree.get_entry(cam_id).unwrap();
    assert_eq!(entry.local_transform.origin, Vec2::new(100.0, 50.0));
    let node_ref = entry.node.borrow();
    let reflect = node_ref.as_reflect().unwrap();
    let props = reflect.get_properties();
    let zoom_prop = props.iter().find(|(name, _, _)| *name == "zoom").unwrap();
    assert_eq!(zoom_prop.2.as_float(), Some(2.0));
}
