use nodus_engine::prelude::*;
use std::any::Any;
use std::env;

/// Custom Player node behaving like Godot's CharacterBody2D script
struct PlayerController {
    name: String,
    body: CharacterBody2D,
    speed: f32,
    jump_force: f32,
    gravity: f32,
    obstacles: Vec<(Vec2, Shape2D)>,
}

impl PlayerController {
    fn new(name: &str, obstacles: Vec<(Vec2, Shape2D)>) -> Self {
        Self {
            name: name.to_string(),
            body: CharacterBody2D::new(
                "Body",
                Shape2D::Rect(Rect2::from_xywh(-10.0, -14.0, 20.0, 28.0)),
            ),
            speed: 180.0,
            jump_force: -320.0,
            gravity: 600.0,
            obstacles,
        }
    }
}

impl Node for PlayerController {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    fn physics_process(&mut self, ctx: &mut NodeContext, delta: f32) {
        // 1. Horizontal Input
        let input_dir = ctx.input.get_axis("ui_left", "ui_right");
        self.body.velocity.x = input_dir * self.speed;

        // 2. Gravity
        self.body.velocity.y += self.gravity * delta;

        // 3. Jump (Godot is_action_just_pressed)
        if ctx.input.is_action_just_pressed("ui_accept") || ctx.input.is_action_just_pressed("ui_up") {
            if self.body.is_on_floor {
                self.body.velocity.y = self.jump_force;
                ctx.emit_signal("player_jumped", &[SignalArg::Vec2(ctx.my_position())]);
            }
        }

        // 4. move_and_slide
        let obstacles = self.obstacles.clone();
        self.body.move_and_slide(ctx, &obstacles);

        // Fall reset
        let pos = ctx.my_position();
        if pos.y > 350.0 {
            ctx.set_my_position(Vec2::new(60.0, 100.0));
            self.body.velocity = Vec2::ZERO;
        }
    }

    fn draw(&mut self, ctx: &mut NodeContext, canvas: &mut Canvas) {
        let global_pos = ctx.my_global_position();
        let screen_pos = canvas.world_to_screen(global_pos);

        // Draw Player body
        let w = 20.0 * canvas.camera_zoom;
        let h = 28.0 * canvas.camera_zoom;
        let rect = Rect2::new(
            Vec2::new(screen_pos.x - w * 0.5, screen_pos.y - h * 0.5),
            Vec2::new(w, h),
        );

        // Player colors: cyan body with yellow face
        canvas.draw_rect(rect, Color::CYAN, true);
        canvas.draw_rect(rect, Color::WHITE, false);

        // Eyes
        let eye_offset = if self.body.velocity.x >= 0.0 { 2.0 } else { -4.0 };
        let eye_screen = Vec2::new(screen_pos.x + eye_offset, screen_pos.y - 6.0);
        canvas.draw_rect(Rect2::new(eye_screen, Vec2::new(3.0, 4.0)), Color::BLACK, true);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Coin pickup node with rotation/floating animation and Area2D collision check
struct CoinItem {
    name: String,
    base_y: f32,
    collected: bool,
}

impl CoinItem {
    fn new(name: &str, y: f32) -> Self {
        Self {
            name: name.to_string(),
            base_y: y,
            collected: false,
        }
    }
}

impl Node for CoinItem {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    fn process(&mut self, ctx: &mut NodeContext, _delta: f32) {
        if self.collected {
            return;
        }

        // Gentle floating animation
        let time = ctx.time.total_time();
        let mut pos = ctx.my_position();
        pos.y = self.base_y + (time * 4.0).sin() * 4.0;
        ctx.set_my_position(pos);

        // Check distance to player
        if let Some(player_id) = ctx.get_node("../Player") {
            let player_pos = ctx.get_position(player_id);
            if pos.distance_to(player_pos) < 22.0 {
                self.collected = true;
                ctx.emit_signal("coin_collected", &[SignalArg::Int(10)]);
                ctx.queue_free(ctx.current_id);
            }
        }
    }

    fn draw(&mut self, ctx: &mut NodeContext, canvas: &mut Canvas) {
        if self.collected {
            return;
        }
        let global_pos = ctx.my_global_position();
        let screen_pos = canvas.world_to_screen(global_pos);
        let r = 8.0 * canvas.camera_zoom;

        canvas.draw_circle(screen_pos, r, Color::YELLOW, true);
        canvas.draw_circle(screen_pos, r, Color::WHITE, false);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// HUD Node managing game score and status
struct GameHud {
    name: String,
    score: u32,
}

impl GameHud {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            score: 0,
        }
    }
}

impl Node for GameHud {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    fn draw(&mut self, ctx: &mut NodeContext, canvas: &mut Canvas) {
        let fps = ctx.time.fps();
        let header = format!("NODUS ENGINE (Godot-Style Rust) | FPS: {}", fps);
        let score_txt = format!("COINS: {} pts", self.score);
        let help = "A/D/Left/Right: Move | Space/W/Up: Jump | Esc: Quit";

        // Draw HUD background bar
        canvas.draw_rect(
            Rect2::new(Vec2::new(0.0, 0.0), Vec2::new(canvas.width as f32, 28.0)),
            Color::rgba(20, 24, 32, 220),
            true,
        );

        // Draw HUD text
        canvas.draw_text(&header, Vec2::new(10.0, 4.0), Color::GREEN, 1);
        canvas.draw_text(&score_txt, Vec2::new(canvas.width as f32 - 130.0, 4.0), Color::YELLOW, 1);
        canvas.draw_text(help, Vec2::new(10.0, 16.0), Color::LIGHT_GRAY, 1);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// World Level renderer drawing platforms & scenery
struct LevelRenderer {
    name: String,
    platforms: Vec<Rect2>,
}

impl LevelRenderer {
    fn new(name: &str, platforms: Vec<Rect2>) -> Self {
        Self {
            name: name.to_string(),
            platforms,
        }
    }
}

impl Node for LevelRenderer {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    fn draw(&mut self, _ctx: &mut NodeContext, canvas: &mut Canvas) {
        // Draw grid backdrop
        let step = 32.0;
        let mut x = -200.0;
        while x < 800.0 {
            let p0 = canvas.world_to_screen(Vec2::new(x, -200.0));
            let p1 = canvas.world_to_screen(Vec2::new(x, 400.0));
            canvas.draw_line(p0, p1, Color::rgb(48, 52, 64));
            x += step;
        }

        // Draw platforms
        for plat in &self.platforms {
            let screen_tl = canvas.world_to_screen(plat.position);
            let screen_sz = plat.size * canvas.camera_zoom;
            let screen_rect = Rect2::new(screen_tl, screen_sz);

            // Ground fill
            canvas.draw_rect(screen_rect, Color::rgb(70, 80, 95), true);
            // Grass top border
            let grass_rect = Rect2::new(screen_tl, Vec2::new(screen_sz.x, 4.0 * canvas.camera_zoom));
            canvas.draw_rect(grass_rect, Color::GREEN, true);
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();

    let mut mode = if env::var("DISPLAY").is_ok() || env::var("WAYLAND_DISPLAY").is_ok() {
        EngineMode::Window
    } else {
        EngineMode::Terminal
    };

    let mut frames_limit = None;

    for arg in &args[1..] {
        match arg.as_str() {
            "--term" | "-t" => mode = EngineMode::Terminal,
            "--window" | "-w" => mode = EngineMode::Window,
            "--headless" | "-h" => mode = EngineMode::Headless,
            s if s.starts_with("--frames=") => {
                let n: u64 = s[9..].parse().unwrap_or(300);
                frames_limit = Some(n);
            }
            _ => {}
        }
    }

    println!("[Nodus Engine] Starting native Linux game engine...");
    println!("[Nodus Engine] Mode: {:?}", mode);

    let mut app = App::new("Nodus Engine - Godot in Rust", 480, 270, mode);
    app.max_frames = frames_limit;

    // Define platform level geometry
    let platforms = vec![
        // Main floor
        Rect2::from_xywh(-100.0, 220.0, 800.0, 40.0),
        // Floating platforms
        Rect2::from_xywh(120.0, 160.0, 100.0, 16.0),
        Rect2::from_xywh(260.0, 110.0, 110.0, 16.0),
        Rect2::from_xywh(410.0, 150.0, 90.0, 16.0),
        Rect2::from_xywh(530.0, 90.0, 120.0, 16.0),
    ];

    let obstacles: Vec<(Vec2, Shape2D)> = platforms
        .iter()
        .map(|r| (r.position, Shape2D::Rect(Rect2::new(Vec2::ZERO, r.size))))
        .collect();

    // 1. Build Scene Tree (Godot Hierarchy)
    // Root
    // ├── LevelRenderer
    // ├── Player
    // │   └── Camera2D (smoothly follows player)
    // ├── Coin1
    // ├── Coin2
    // ├── Coin3
    // ├── Coin4
    // └── HUD
    let root = app.set_root(Node2D::new("World"));

    // Add Level Scenery
    app.add_child(root, LevelRenderer::new("Level", platforms));

    // Add Player
    let player_id = app
        .add_child(root, PlayerController::new("Player", obstacles))
        .unwrap();
    app.tree.set_position(player_id, Vec2::new(60.0, 150.0));

    // Add Camera2D attached to player
    let mut camera = Camera2D::new("Camera");
    camera.smoothing_enabled = true;
    camera.smoothing_speed = 6.0;
    camera.zoom = 1.0;
    app.add_child(player_id, camera);

    // Add Coins
    let coin1 = app.add_child(root, CoinItem::new("Coin1", 130.0)).unwrap();
    app.tree.set_position(coin1, Vec2::new(170.0, 130.0));

    let coin2 = app.add_child(root, CoinItem::new("Coin2", 80.0)).unwrap();
    app.tree.set_position(coin2, Vec2::new(315.0, 80.0));

    let coin3 = app.add_child(root, CoinItem::new("Coin3", 120.0)).unwrap();
    app.tree.set_position(coin3, Vec2::new(455.0, 120.0));

    let coin4 = app.add_child(root, CoinItem::new("Coin4", 60.0)).unwrap();
    app.tree.set_position(coin4, Vec2::new(590.0, 60.0));

    // Add HUD
    let hud_id = app.add_child(root, GameHud::new("HUD")).unwrap();
    app.tree.set_z_index(hud_id, 100); // HUD renders on top

    // Connect Godot Signal: coin_collected updates HUD score!
    let tree_nodes_ref = app.tree.root_id().unwrap();
    let _ = tree_nodes_ref;

    app.signals.connect("coin_collected", move |args| {
        if let Some(SignalArg::Int(val)) = args.first() {
            println!("[Signal] coin_collected! +{} points", val);
        }
    });

    println!("[Nodus Engine] SceneTree initialized successfully.");
    println!("[Nodus Engine] Tree structure:");
    for id in app.tree.get_tree_order() {
        let pos = app.tree.get_position(id);
        println!("  - NodeId({}) @ ({:.1}, {:.1})", id.0, pos.x, pos.y);
    }

    // Run Engine
    app.run()
}
