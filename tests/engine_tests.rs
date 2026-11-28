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

#[test]
fn test_math3d_vec3_mat4_and_projection() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let b = Vec3::new(4.0, -5.0, 6.0);
    assert_eq!(a + b, Vec3::new(5.0, -3.0, 9.0));
    assert!((a.dot(b) - 12.0).abs() < 1e-5);
    assert_eq!(Vec3::RIGHT.cross(Vec3::UP), Vec3::BACK);
    assert!((Vec3::new(3.0, 0.0, 4.0).length() - 5.0).abs() < 1e-5);

    let trs = Mat4::from_trs(
        Vec3::new(10.0, -3.0, 5.0),
        Vec3::new(0.2, 0.7, -0.3),
        Vec3::new(2.0, 1.5, 0.5),
    );
    let inv = trs.inverse().expect("TRS must be invertible");
    let p = Vec3::new(1.5, -2.0, 3.5);
    let back = inv.transform_point(trs.transform_point(p));
    assert!(p.distance_to(back) < 1e-4);

    // Perspective projection maps view z=-near -> NDC z=0.0 and z=-far -> NDC z=1.0
    let near = 0.5;
    let far = 50.0;
    let proj = Mat4::perspective_rh(60.0f32.to_radians(), 16.0 / 9.0, near, far);
    let view = Mat4::look_at_rh(Vec3::new(0.0, 0.0, 10.0), Vec3::ZERO, Vec3::UP);

    let near_pt = Vec3::new(0.0, 0.0, 10.0 - near);
    let far_pt = Vec3::new(0.0, 0.0, 10.0 - far);
    let vp = proj * view;

    let clip_near = vp.mul_vec4(Vec4::from_vec3(near_pt, 1.0));
    let ndc_near_z = clip_near.z / clip_near.w;
    assert!(ndc_near_z.abs() < 1e-4, "Expected ~0.0, got {}", ndc_near_z);

    let clip_far = vp.mul_vec4(Vec4::from_vec3(far_pt, 1.0));
    let ndc_far_z = clip_far.z / clip_far.w;
    assert!(
        (ndc_far_z - 1.0).abs() < 1e-4,
        "Expected ~1.0, got {}",
        ndc_far_z
    );
}

#[test]
fn test_physics3d_collisions_and_raycast() {
    let box_a = Shape3D::Box {
        half_extents: Vec3::splat(1.0),
    };
    let box_b = Shape3D::Box {
        half_extents: Vec3::splat(1.0),
    };
    let col = check_collision_3d(Vec3::new(1.5, 0.0, 0.0), &box_a, Vec3::ZERO, &box_b)
        .expect("Overlapping boxes collide");
    assert_eq!(col.normal, Vec3::RIGHT);
    assert!((col.depth - 0.5).abs() < 1e-4);

    let sph_a = Shape3D::Sphere { radius: 1.0 };
    let sph_b = Shape3D::Sphere { radius: 0.5 };
    assert!(check_collision_3d(Vec3::ZERO, &sph_a, Vec3::new(1.2, 0.0, 0.0), &sph_b).is_some());
    assert!(check_collision_3d(Vec3::ZERO, &sph_a, Vec3::new(2.0, 0.0, 0.0), &sph_b).is_none());

    // Sphere vs Box
    let sb = check_collision_3d(Vec3::new(0.0, 1.4, 0.0), &sph_b, Vec3::ZERO, &box_b)
        .expect("Sphere overlaps top of box");
    assert_eq!(sb.normal, Vec3::UP);

    // Capsule vs Box
    let cap = Shape3D::Capsule {
        radius: 0.4,
        height: 1.8,
    };
    assert!(check_collision_3d(Vec3::new(0.0, 1.8, 0.0), &cap, Vec3::ZERO, &box_b).is_some());

    // Raycast
    let colliders = vec![
        (Vec3::new(0.0, 0.0, -5.0), box_a),
        (Vec3::new(0.0, 0.0, -10.0), sph_a),
    ];
    let ray = Ray3D::new(Vec3::ZERO, Vec3::FORWARD);
    let hit = raycast_colliders_3d(ray, 50.0, &colliders).expect("Ray must hit closer box");
    assert_eq!(hit.0, 0);
    assert!((hit.1 - 4.0).abs() < 1e-4);
    assert_eq!(hit.2, Vec3::BACK);
}

#[test]
fn test_character_body3d_move_and_slide() {
    let mut body = CharacterBody3D::new(
        "Player3D",
        Shape3D::Capsule {
            radius: 0.4,
            height: 1.6,
        },
    );
    let obstacles = vec![
        // Floor at y=0 (top surface at y=0.5)
        (
            Vec3::new(0.0, 0.0, 0.0),
            Shape3D::Box {
                half_extents: Vec3::new(10.0, 0.5, 10.0),
            },
        ),
        // Wall at x=2.0 (west face at x=1.5)
        (
            Vec3::new(2.0, 1.5, 0.0),
            Shape3D::Box {
                half_extents: Vec3::new(0.5, 1.5, 5.0),
            },
        ),
    ];

    let mut pos = Vec3::new(0.0, 1.6, 0.0);
    for _ in 0..60 {
        body.velocity.y -= 20.0 * (1.0 / 60.0);
        body.velocity.x = 4.0;
        body.velocity.z = -2.0;
        pos = body.step_move_and_slide(pos, 1.0 / 60.0, &obstacles);
    }

    assert!(body.is_on_floor, "Character must land on floor");
    assert!(body.is_on_wall, "Character must slide against wall");
    assert!(pos.x <= 1.15, "Character must not tunnel through wall");
    assert!(pos.z < -0.5, "Character must keep sliding along Z");
}

#[test]
fn test_renderer3d_depth_occlusion_and_backface_culling() {
    let mut canvas = Canvas::new(160, 120);
    let cam = CameraState3D::from_look_at(
        Vec3::new(0.0, 0.0, 5.0),
        Vec3::ZERO,
        Vec3::UP,
        60.0f32.to_radians(),
        160.0 / 120.0,
        0.1,
        50.0,
    );
    canvas.set_camera_3d(cam);

    // Draw closer green quad first, then farther red quad behind it -> green must remain!
    let quad = Mesh3D::cube(Vec3::new(1.5, 1.5, 0.1));
    let mut mat_green = Material3D::emissive(Color::GREEN);
    let mut mat_red = Material3D::emissive(Color::RED);
    mat_green.unlit = true;
    mat_red.unlit = true;

    canvas.clear(Color::BLACK);
    canvas.draw_mesh_3d(&quad, &Mat4::from_translation(Vec3::new(0.0, 0.0, 1.0)), &mat_green);
    canvas.draw_mesh_3d(&quad, &Mat4::from_translation(Vec3::new(0.0, 0.0, -1.0)), &mat_red);
    assert_eq!(canvas.get_pixel(80, 60), Color::GREEN);

    // Backface culling test: a single CW triangle viewed from +Z should be culled unless double_sided=true
    let back_tri = Mesh3D::new(
        vec![
            Vertex3D::new(Vec3::new(0.0, 1.0, 0.0), Vec3::FORWARD, Vec2::ZERO, Color::WHITE),
            Vertex3D::new(Vec3::new(1.0, -1.0, 0.0), Vec3::FORWARD, Vec2::ZERO, Color::WHITE),
            Vertex3D::new(Vec3::new(-1.0, -1.0, 0.0), Vec3::FORWARD, Vec2::ZERO, Color::WHITE),
        ],
        vec![[0, 1, 2]],
    );
    canvas.clear(Color::BLACK);
    canvas.draw_mesh_3d(&back_tri, &Mat4::IDENTITY, &mat_red);
    assert_eq!(canvas.render_3d.triangles_drawn, 0);
    assert_eq!(canvas.get_pixel(80, 60), Color::BLACK);

    mat_red.double_sided = true;
    canvas.clear(Color::BLACK);
    canvas.draw_mesh_3d(&back_tri, &Mat4::IDENTITY, &mat_red);
    assert_eq!(canvas.render_3d.triangles_drawn, 1);
    assert_eq!(canvas.get_pixel(80, 60), Color::RED);
}

#[test]
fn test_renderer3d_near_plane_clipping_and_textures() {
    let mut canvas = Canvas::new(160, 120);
    let cam = CameraState3D::from_look_at(
        Vec3::new(0.0, 0.0, 2.0),
        Vec3::ZERO,
        Vec3::UP,
        65.0f32.to_radians(),
        160.0 / 120.0,
        0.5,
        50.0,
    );
    canvas.set_camera_3d(cam);

    // Triangle crosses behind camera (z=3.0, behind eye at z=2.0) and in front (z=0.0)
    let span_tri = Mesh3D::new(
        vec![
            Vertex3D::new(Vec3::new(0.0, 0.8, 0.0), Vec3::BACK, Vec2::new(0.5, 0.0), Color::WHITE),
            Vertex3D::new(Vec3::new(-1.2, -0.8, 3.0), Vec3::BACK, Vec2::new(0.0, 1.0), Color::WHITE),
            Vertex3D::new(Vec3::new(1.2, -0.8, 3.0), Vec3::BACK, Vec2::new(1.0, 1.0), Color::WHITE),
        ],
        vec![[0, 1, 2]],
    );

    let tex = std::rc::Rc::new(Texture::from_color(8, 8, Color::CYAN));
    let mut mat = Material3D::textured(tex);
    mat.unlit = true;
    mat.double_sided = true;

    canvas.clear(Color::BLACK);
    canvas.draw_mesh_3d(&span_tri, &Mat4::IDENTITY, &mat);
    assert!(canvas.render_3d.triangles_drawn >= 1);
}

#[test]
fn test_mesh3d_obj_loader_and_primitives() {
    let obj_src = "\
        v 0 0 0\n\
        v 1 0 0\n\
        v 1 1 0\n\
        v 0 1 0\n\
        vt 0 0\n\
        vt 1 0\n\
        vt 1 1\n\
        vt 0 1\n\
        f 1/1 2/2 3/3 4/4\n";
    let mesh = Mesh3D::from_obj_str(obj_src).expect("OBJ quad should fan-triangulate");
    assert_eq!(mesh.indices.len(), 2);
    assert_eq!(mesh.vertices.len(), 6);
    assert!((mesh.vertices[0].normal - Vec3::BACK).length() < 1e-4);

    for preset in [
        "cube", "sphere", "plane", "cylinder", "cone", "pyramid", "torus", "capsule",
    ] {
        let p = Mesh3D::from_preset(preset);
        assert!(!p.vertices.is_empty(), "Preset '{}' has vertices", preset);
        assert!(!p.indices.is_empty(), "Preset '{}' has triangles", preset);
    }
}

#[test]
fn test_scene3d_serialization_and_play_stop_snapshot() {
    let mut tree = SceneTree::new();
    let root_id = tree.set_root(Node3D::new("World3D"));

    let mut mesh = MeshInstance3D::new("HeroCrate", "cube", Color::rgb(210, 180, 120));
    mesh.set_texture_source("proc:crate");
    let mesh_id = tree.add_child(root_id, mesh).unwrap();
    tree.set_position_3d(mesh_id, Vec3::new(2.0, 1.5, -3.0));
    tree.set_rotation_3d(mesh_id, Vec3::new(0.1, 0.5, 0.0));
    tree.set_scale_3d(mesh_id, Vec3::new(1.5, 2.0, 1.5));

    let cam = Camera3D::new("Cam3D");
    let cam_id = tree.add_child(root_id, cam).unwrap();
    tree.set_position_3d(cam_id, Vec3::new(0.0, 4.0, 9.0));

    let sun = DirectionalLight3D::new("Sun3D");
    tree.add_child(root_id, sun);

    let pt = PointLight3D::new("Torch3D");
    tree.add_child(root_id, pt);

    let body = CharacterBody3D::new("Player3D", Shape3D::Capsule { radius: 0.4, height: 1.8 });
    tree.add_child(root_id, body);

    let col = Collider3D::new("Wall3D", Shape3D::Box { half_extents: Vec3::new(2.0, 1.0, 0.5) });
    tree.add_child(root_id, col);

    let area = Area3D::new("Trigger3D", Shape3D::Sphere { radius: 2.5 });
    tree.add_child(root_id, area);

    let baseline = SceneSerializer::save_to_string(&tree).expect("Save 3D scene");
    let restored = SceneSerializer::load_from_string(&baseline).expect("Load 3D scene");
    let restored_json = SceneSerializer::save_to_string(&restored).expect("Re-save 3D scene");

    assert_eq!(restored.node_count(), tree.node_count());
    assert_eq!(restored.get_position_3d(mesh_id), Vec3::new(2.0, 1.5, -3.0));
    assert_eq!(restored.get_rotation_3d(mesh_id), Vec3::new(0.1, 0.5, 0.0));
    assert_eq!(restored.get_scale_3d(mesh_id), Vec3::new(1.5, 2.0, 1.5));
    assert_eq!(baseline, restored_json);

    // Also verify assets/showcase_3d.nodus loads cleanly
    let showcase_src = std::fs::read_to_string("assets/showcase_3d.nodus")
        .expect("assets/showcase_3d.nodus exists");
    let showcase_tree =
        SceneSerializer::load_from_string(&showcase_src).expect("showcase_3d.nodus loads");
    assert!(showcase_tree.node_count() >= 7);
}

#[test]
fn test_water3d_wave_height_normal_and_ripples() {
    let mut water = WaterVolume3D::new(Vec3::new(0.0, -1.0, 0.0), Vec3::new(8.0, 1.0, 8.0));
    water.wave_amplitude = 0.2;
    water.wave_speed = 2.0;

    let h0 = water.surface_height(1.5, -2.0, 0.0);
    let h1 = water.surface_height(1.5, -2.0, 0.9);
    assert!((h0 - h1).abs() > 1e-3, "Wave height must evolve over time");

    let n = water.surface_normal(1.5, -2.0, 0.4);
    assert!(n.y > 0.85, "Water normal must point upward, got {:?}", n);
    assert!((n.length() - 1.0).abs() < 1e-4, "Normal must be unit length");

    // Disable ambient waves and test localized expanding ripple
    water.wave_amplitude = 0.0;
    let base_y = water.base_surface_y();
    water.add_ripple(0.0, 0.0, 1.0, 0.25);

    // At t = 1.5s (age = 0.5s, speed = 3.4, wavelength = 1.5), crest is at front + 0.25*wavelength = 2.075m
    let r_wave = water.surface_height(2.075, 0.0, 1.5);
    let r_far = water.surface_height(7.5, 0.0, 1.5);
    assert!(
        (r_wave - base_y).abs() > (r_far - base_y).abs(),
        "Ripple wave crest near wavefront should exceed far undisturbed surface"
    );
}

#[test]
fn test_water3d_buoyancy_floating_vs_sinking() {
    let mut water = WaterVolume3D::new(Vec3::new(0.0, -2.0, 0.0), Vec3::new(10.0, 2.0, 10.0));
    water.wave_amplitude = 0.0;
    water.flow_velocity = Vec3::new(1.2, 0.0, -0.4);
    let gravity = 20.0;
    let dt = 1.0 / 60.0;

    // 1. Wood block (density 500 kg/m^3 < 1000) dropped from y=1.5 should float near surface y=0.0
    let mut wood_pos = Vec3::new(0.0, 1.5, 0.0);
    let mut wood_vel = Vec3::ZERO;
    let mut splashed = false;
    let mut was_sub = false;
    for step in 0..360 {
        let t = step as f32 * dt;
        let b = water.evaluate_buoyancy(wood_pos, wood_vel, 1.0, 500.0, gravity, t);
        if WaterVolume3D::check_splash(was_sub, b.is_submerged, wood_vel.y).is_some() {
            splashed = true;
        }
        was_sub = b.is_submerged;
        wood_vel.y -= gravity * dt;
        wood_vel += b.acceleration * dt;
        wood_pos += wood_vel * dt;
    }
    assert!(splashed, "Wood falling into water must trigger splash event");
    assert!(
        wood_pos.y > -0.35 && wood_pos.y < 0.35,
        "Wood (500 kg/m3) must float around surface y=0, got y={}",
        wood_pos.y
    );
    assert!(
        wood_vel.y.abs() < 0.2,
        "Damped buoyancy should settle vertical oscillation, got vy={}",
        wood_vel.y
    );
    assert!(
        wood_pos.x > 1.0 && wood_pos.z < -0.3,
        "Water flow_velocity must drift floating object: pos={:?}",
        wood_pos
    );

    // 2. Heavy stone block (density 2500 kg/m^3 > 1000) must sink below surface
    let mut stone_pos = Vec3::new(0.0, 0.0, 0.0);
    let mut stone_vel = Vec3::ZERO;
    for step in 0..180 {
        let t = step as f32 * dt;
        let b = water.evaluate_buoyancy(stone_pos, stone_vel, 1.0, 2500.0, gravity, t);
        stone_vel.y -= gravity * dt;
        stone_vel += b.acceleration * dt;
        stone_pos += stone_vel * dt;
    }
    assert!(
        stone_pos.y < -1.5,
        "Stone (2500 kg/m3) must sink deep below surface, got y={}",
        stone_pos.y
    );
}

#[test]
fn test_water3d_node_serialization_and_translucent_render() {
    let mut tree = SceneTree::new();
    let root_id = tree.set_root(Node3D::new("WaterWorld"));

    // Underwater red cube at y = -0.8
    let cube = MeshInstance3D::new("UnderwaterCube", "cube", Color::RED);
    let cube_id = tree.add_child(root_id, cube).unwrap();
    tree.set_position_3d(cube_id, Vec3::new(0.0, -0.8, 0.0));

    // Translucent Water3D surface above it
    let water = Water3D::new("Pond", Vec3::new(8.0, 0.4, 8.0));
    let water_id = tree.add_child(root_id, water).unwrap();
    tree.set_position_3d(water_id, Vec3::new(0.0, 0.0, 0.0));

    let mut cam = Camera3D::new("TopCam");
    cam.use_look_at = true;
    cam.look_at_target = Vec3::new(0.0, -0.4, 0.0);
    let cam_id = tree.add_child(root_id, cam).unwrap();
    tree.set_position_3d(cam_id, Vec3::new(0.0, 3.0, 3.0));

    let json = SceneSerializer::save_to_string(&tree).expect("Save Water3D scene");
    let loaded = SceneSerializer::load_from_string(&json).expect("Load Water3D scene");
    assert_eq!(loaded.node_count(), tree.node_count());

    let mut canvas = Canvas::new(320, 240);
    let input = InputMap::new();
    let time = Time::new();
    let mut signals = SignalBus::new();
    let mut loaded_mut = loaded;
    loaded_mut.draw(&input, &time, &mut signals, &mut canvas);

    assert!(canvas.render_3d.triangles_drawn > 10);
    // Center pixel sees red cube blended with translucent blue water (both R > 20 and B > 40)
    let center = canvas.get_pixel(160, 120);
    assert!(
        center.r > 20 && center.b > 40,
        "Expected translucent water blended over red cube, got {:?}",
        center
    );
}

#[test]
fn test_skeleton_fk_pose_blending_and_two_bone_ik() {
    use nodus_engine::animation::humanoid_bones;

    let mut sk = Skeleton::humanoid(1.0);
    assert_eq!(sk.bones.len(), 15);

    let root = Mat4::from_translation(Vec3::new(1.0, 2.0, -3.0));
    sk.compute_world_matrices(root);
    let hips_pos = sk.bone_world_position(humanoid_bones::HIPS);
    let head_pos = sk.bone_world_position(humanoid_bones::HEAD);
    assert!((hips_pos - Vec3::new(1.0, 2.0, -3.0)).length() < 1e-4);
    assert!(head_pos.y > hips_pos.y + 0.6);

    // Procedural animator Walk vs Sprint + UpperBody Aim blending
    let mut anim = HumanoidAnimator::new();
    let mut params = HumanoidAnimParams {
        state: HumanoidAnimState::Sprint,
        speed_xz: 9.5,
        velocity_y: 0.0,
        turn_rate: 0.2,
        upper_action: UpperBodyAction::AimRifle {
            pitch: 0.25,
            recoil: 0.5,
        },
        landing_squash: 0.0,
    };
    for _ in 0..10 {
        anim.update(&mut sk, &params, 1.0 / 60.0);
    }
    sk.compute_world_matrices(root);
    let leg_z = sk.bone_world_position(humanoid_bones::SHIN_L).z;
    assert!((leg_z - (-3.0)).abs() > 0.01, "Sprint stride must swing leg along Z");

    // Two-bone IK on right arm reaching forward & slightly up
    params.state = HumanoidAnimState::Idle;
    anim.update(&mut sk, &params, 0.2);
    let shoulder_r = sk.bone_world_position(humanoid_bones::UPPER_ARM_R);
    let hand_target = shoulder_r + Vec3::new(0.05, 0.08, -0.40);
    let pole = shoulder_r + Vec3::new(0.25, -0.25, 0.35);
    sk.solve_two_bone_ik(
        humanoid_bones::UPPER_ARM_R,
        humanoid_bones::FOREARM_R,
        root,
        hand_target,
        pole,
        1.0,
    );
    let elbow_world = sk.bone_world_position(humanoid_bones::FOREARM_R);
    let forearm_m = sk.world_matrices[humanoid_bones::FOREARM_R];
    let hand_tip = forearm_m.transform_point(Vec3::DOWN * sk.bones[humanoid_bones::FOREARM_R].length);
    for pos in [elbow_world, hand_tip] {
        assert!(pos.x.is_finite() && pos.y.is_finite() && pos.z.is_finite());
    }
    assert!(
        hand_tip.distance_to(hand_target) < 0.22,
        "IK end-effector should reach near target ({} vs {})",
        hand_tip.distance_to(hand_target),
        0.22
    );
}

#[test]
fn test_rigidbody3d_gravity_bounce_stacking_and_impulse() {
    let ground = vec![(
        Vec3::new(0.0, -0.5, 0.0),
        Shape3D::Box {
            half_extents: Vec3::new(12.0, 0.5, 12.0),
        },
    )];

    // Stack crate B above crate A
    let mut bodies = vec![
        RigidBody3D::new_box(Vec3::new(0.0, 2.0, 0.0), Vec3::splat(0.5), 10.0),
        RigidBody3D::new_box(Vec3::new(0.0, 3.6, 0.0), Vec3::splat(0.5), 10.0),
    ];

    let dt = 1.0 / 60.0;
    for _ in 0..180 {
        step_rigid_bodies_3d(&mut bodies, &ground, dt, 24.0);
    }

    assert!(bodies[0].is_grounded, "Bottom crate must rest on floor");
    assert!(
        (bodies[0].position.y - 0.5).abs() < 0.08,
        "Bottom crate should rest near y=0.5, got {}",
        bodies[0].position.y
    );
    assert!(
        bodies[1].position.y >= bodies[0].position.y + 0.85,
        "Top crate must stack atop bottom crate (bot={}, top={})",
        bodies[0].position.y,
        bodies[1].position.y
    );

    // Off-center impulse must impart linear velocity and angular spin & wake sleeping bodies
    let contact = bodies[1].position + Vec3::new(0.4, 0.0, 0.4);
    bodies[1].apply_impulse(Vec3::new(45.0, 12.0, 0.0), contact);
    assert!(!bodies[1].sleeping);
    assert!(bodies[1].velocity.x > 1.5);
    assert!(bodies[1].angular_velocity.length() > 0.1);
}

#[test]
fn test_character_motor3d_movement_step_up_crouch_wall_jump_and_fall_damage() {
    let dt = 1.0 / 60.0;

    // 1. Step-up & Crouch ceiling clearance test
    let obstacles = vec![
        // Main floor: top at y = 0.0
        (
            Vec3::new(0.0, -0.5, 0.0),
            Shape3D::Box {
                half_extents: Vec3::new(16.0, 0.5, 16.0),
            },
        ),
        // Low step at z = -3.0: top at y = 0.35 (< step_height 0.55)
        (
            Vec3::new(0.0, 0.175, -3.5),
            Shape3D::Box {
                half_extents: Vec3::new(3.0, 0.175, 1.0),
            },
        ),
        // Low ceiling tunnel at z = -7.0: clearance = 1.25m
        (
            Vec3::new(0.0, 1.65, -7.5),
            Shape3D::Box {
                half_extents: Vec3::new(3.0, 0.4, 1.5),
            },
        ),
        // Wall at x = 2.0 (west face at x = 1.5) for wall-jump
        (
            Vec3::new(2.0, 4.0, 4.0),
            Shape3D::Box {
                half_extents: Vec3::new(0.5, 4.0, 3.0),
            },
        ),
    ];

    let mut motor = CharacterMotor3D::new(Vec3::new(0.0, 0.9, -1.0), MotorConfig::default());
    // Settle on floor and walk forward (-Z) onto the 0.35m step (spans z in [-4.5, -2.5])
    for _ in 0..35 {
        let inp = MotorInput {
            wish_dir: Vec3::FORWARD,
            sprint: false,
            ..Default::default()
        };
        motor.step(&inp, dt, &obstacles);
    }
    assert!(
        motor.position.y > 1.15 && motor.is_on_floor,
        "Character must smoothly step up onto 0.35m ledge, pos={:?}",
        motor.position
    );

    // Move under low ceiling crouched, then release crouch -> must stay crouched under ceiling
    motor.reset(Vec3::new(0.0, 0.9, -5.6));
    for _ in 0..40 {
        let inp = MotorInput {
            wish_dir: Vec3::FORWARD,
            crouch: true,
            ..Default::default()
        };
        motor.step(&inp, dt, &obstacles);
    }
    assert!(motor.position.z < -6.4 && motor.is_crouching);
    // Release crouch while still inside low ceiling
    let idle = MotorInput::default();
    motor.step(&idle, dt, &obstacles);
    assert!(
        motor.is_crouching,
        "Character must remain crouched when ceiling blocks standing"
    );

    // 2. Wall slide + wall jump
    motor.reset(Vec3::new(0.8, 3.2, 4.0));
    motor.velocity = Vec3::new(5.0, -4.0, 0.0);
    for _ in 0..10 {
        let push_wall = MotorInput {
            wish_dir: Vec3::RIGHT,
            ..Default::default()
        };
        motor.step(&push_wall, dt, &obstacles);
    }
    assert!(motor.is_on_wall, "Character must detect wall contact");
    let wall_jump_in = MotorInput {
        wish_dir: Vec3::RIGHT,
        jump_pressed: true,
        jump_held: true,
        ..Default::default()
    };
    motor.step(&wall_jump_in, dt, &obstacles);
    assert!(motor.velocity.x < -4.0 && motor.velocity.y > 6.0, "Wall jump must push away & upward");

    // 3. High fall damage vs Tactical Roll damage reduction
    let drop_floor = vec![(
        Vec3::new(0.0, -0.5, 0.0),
        Shape3D::Box {
            half_extents: Vec3::new(10.0, 0.5, 10.0),
        },
    )];
    motor.reset(Vec3::new(0.0, 12.0, 0.0));
    let mut unrolled_land = None;
    for _ in 0..120 {
        if let Some(ev) = motor.step(&MotorInput::default(), dt, &drop_floor) {
            unrolled_land = Some(ev);
            break;
        }
    }
    let ev_raw = unrolled_land.expect("High fall must emit LandingEvent");
    assert!(ev_raw.damage > 10.0, "High unrolled fall must deal significant damage, got {:?}", ev_raw);

    // Same height drop with Roll pressed right before impact
    motor.reset(Vec3::new(0.0, 12.0, 0.0));
    let mut rolled_land = None;
    for step in 0..120 {
        let mut inp = MotorInput::default();
        if motor.velocity.y < -14.0 || step == 46 {
            inp.roll_pressed = true;
        }
        if let Some(ev) = motor.step(&inp, dt, &drop_floor) {
            rolled_land = Some(ev);
            break;
        }
    }
    let ev_roll = rolled_land.expect("Rolled fall must emit LandingEvent");
    assert!(ev_roll.roll_saved, "Tactical roll buffer must save landing");
    assert!(
        ev_roll.damage < ev_raw.damage * 0.6,
        "Roll must strongly reduce fall damage ({} vs {})",
        ev_roll.damage,
        ev_raw.damage
    );
}

#[test]
fn test_npc_ai_vision_los_hearing_alert_and_obstacle_avoidance() {
    let pillar = vec![
        (
            Vec3::new(0.0, -0.5, 0.0),
            Shape3D::Box {
                half_extents: Vec3::new(20.0, 0.5, 20.0),
            },
        ),
        (
            Vec3::new(0.0, 1.5, -4.0),
            Shape3D::Box {
                half_extents: Vec3::new(1.5, 1.5, 0.6),
            },
        ),
    ];

    let mut brain = NpcBrain::new(
        NpcRole::Sentinel,
        Team::Hostile,
        vec![Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 1.0, -2.0)],
    );

    // 1. Blocked by wall at z=-4 -> remains Unaware even though player is at z=-8
    let dec_blocked = brain.evaluate(
        Vec3::new(0.0, 1.0, 0.0),
        0.0,
        true,
        1.0,
        Some((Vec3::new(0.0, 1.0, -8.0), false)),
        None,
        &[],
        &[],
        &pillar,
        0.1,
    );
    assert_eq!(brain.alert, AlertLevel::Unaware);
    assert!(dec_blocked.fire_projectile.is_none());

    // 2. Gunshot sound nearby triggers Suspicious/Alert investigation
    let sounds = [SoundEvent {
        position: Vec3::new(5.0, 1.0, -6.0),
        radius: 15.0,
        team: Team::Player,
        priority: 1.0,
    }];
    brain.evaluate(
        Vec3::new(0.0, 1.0, 0.0),
        0.0,
        true,
        1.0,
        Some((Vec3::new(0.0, 1.0, -8.0), false)),
        None,
        &[],
        &sounds,
        &pillar,
        0.1,
    );
    assert_ne!(brain.alert, AlertLevel::Unaware);
    assert_eq!(brain.last_known_target, Some(Vec3::new(5.0, 1.0, -6.0)));

    // 3. Clear Line of Sight triggers Alert, callout, and whisker obstacle avoidance around z=-4 wall
    brain.attack_cooldown = 0.0;
    let mut alert_dec = brain.evaluate(
        Vec3::new(4.0, 1.0, 0.0),
        0.0,
        true,
        1.0,
        Some((Vec3::new(4.0, 1.0, -8.0), false)),
        None,
        &[],
        &[],
        &pillar,
        0.05,
    );
    for _ in 0..12 {
        if brain.alert == AlertLevel::Alert {
            break;
        }
        alert_dec = brain.evaluate(
            Vec3::new(4.0, 1.0, 0.0),
            0.0,
            true,
            1.0,
            Some((Vec3::new(4.0, 1.0, -8.0), false)),
            None,
            &[],
            &[],
            &pillar,
            0.05,
        );
    }
    assert_eq!(brain.alert, AlertLevel::Alert);
    assert!(brain.has_los);
    assert!(alert_dec.broadcast_alert.is_some());
}


