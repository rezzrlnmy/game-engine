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
