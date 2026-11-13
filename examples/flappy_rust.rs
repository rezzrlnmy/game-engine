use nodus_engine::prelude::*;
use std::any::Any;

struct Bird {
    name: String,
    velocity_y: f32,
    gravity: f32,
    jump_strength: f32,
    alive: bool,
}

impl Bird {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            velocity_y: 0.0,
            gravity: 700.0,
            jump_strength: -260.0,
            alive: true,
        }
    }
}

impl Node for Bird {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    fn physics_process(&mut self, ctx: &mut NodeContext, delta: f32) {
        if !self.alive {
            return;
        }

        // Jump input (Space / W / Up arrow)
        if ctx.is_action_just_pressed("ui_accept") || ctx.is_action_just_pressed("ui_up") {
            self.velocity_y = self.jump_strength;
            ctx.emit_signal("flap", &[]);
        }

        self.velocity_y += self.gravity * delta;
        let mut pos = ctx.my_position();
        pos.y += self.velocity_y * delta;

        // Ground & ceiling bounds
        if pos.y > 220.0 {
            pos.y = 220.0;
            self.alive = false;
            ctx.emit_signal("game_over", &[]);
        }
        if pos.y < 10.0 {
            pos.y = 10.0;
            self.velocity_y = 0.0;
        }

        ctx.set_my_position(pos);
    }

    fn draw(&mut self, ctx: &mut NodeContext, canvas: &mut Canvas) {
        let pos = canvas.world_to_screen(ctx.my_global_position());
        // Bird body: yellow circle with eye and beak
        let color = if self.alive { Color::YELLOW } else { Color::RED };
        canvas.draw_circle(pos, 10.0, color, true);
        canvas.draw_circle(pos, 10.0, Color::BLACK, false);

        // Eye
        canvas.draw_rect(
            Rect2::new(Vec2::new(pos.x + 3.0, pos.y - 4.0), Vec2::new(3.0, 3.0)),
            Color::BLACK,
            true,
        );
        // Beak
        canvas.draw_rect(
            Rect2::new(Vec2::new(pos.x + 8.0, pos.y), Vec2::new(5.0, 3.0)),
            Color::rgb(255, 120, 0),
            true,
        );
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

struct PipeSpawner {
    name: String,
    pipe_x: f32,
    gap_y: f32,
    speed: f32,
    score: u32,
}

impl PipeSpawner {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            pipe_x: 360.0,
            gap_y: 110.0,
            speed: 120.0,
            score: 0,
        }
    }
}

impl Node for PipeSpawner {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    fn physics_process(&mut self, ctx: &mut NodeContext, delta: f32) {
        self.pipe_x -= self.speed * delta;

        // Reset pipe once offscreen
        if self.pipe_x < -40.0 {
            self.pipe_x = 360.0;
            // Shift gap position
            self.gap_y = 60.0 + ((ctx.time.total_time() * 100.0) as u32 % 100) as f32;
            self.score += 1;
            ctx.emit_signal("score_up", &[SignalArg::Int(self.score as i64)]);
        }

        // Check collision against Bird
        if let Some(bird_id) = ctx.get_node("../Bird") {
            let bird_pos = ctx.get_position(bird_id);
            let in_x = bird_pos.x + 10.0 > self.pipe_x && bird_pos.x - 10.0 < self.pipe_x + 36.0;
            let hit_top = bird_pos.y - 10.0 < self.gap_y - 35.0;
            let hit_bot = bird_pos.y + 10.0 > self.gap_y + 35.0;

            if in_x && (hit_top || hit_bot) {
                ctx.emit_signal("game_over", &[]);
            }
        }
    }

    fn draw(&mut self, _ctx: &mut NodeContext, canvas: &mut Canvas) {
        let x = self.pipe_x;
        let gap_top = self.gap_y - 35.0;
        let gap_bot = self.gap_y + 35.0;

        // Top Pipe
        let top_rect = Rect2::new(Vec2::new(x, 0.0), Vec2::new(36.0, gap_top));
        canvas.draw_rect(top_rect, Color::GREEN, true);
        canvas.draw_rect(top_rect, Color::WHITE, false);

        // Bottom Pipe
        let bot_rect = Rect2::new(
            Vec2::new(x, gap_bot),
            Vec2::new(36.0, canvas.height as f32 - gap_bot),
        );
        canvas.draw_rect(bot_rect, Color::GREEN, true);
        canvas.draw_rect(bot_rect, Color::WHITE, false);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

fn main() -> Result<(), String> {
    let mode = if std::env::var("DISPLAY").is_ok() || std::env::var("WAYLAND_DISPLAY").is_ok() {
        EngineMode::Window
    } else {
        EngineMode::Terminal
    };

    let mut app = App::new("Flappy Bird (Nodus Engine - 100% Rust Native)", 360, 240, mode);

    let root = app.set_root(Node2D::new("GameRoot"));

    // Spawn Bird
    let bird_id = app.add_child(root, Bird::new("Bird")).unwrap();
    app.tree.set_position(bird_id, Vec2::new(80.0, 100.0));

    // Spawn Pipe Spawner
    app.add_child(root, PipeSpawner::new("Pipes")).unwrap();

    // HUD Label
    let hud = Label::new("HUD", "FLAPPY RUST | Space/W: Flap")
        .with_style(Color::WHITE, 1, true);
    let hud_id = app.add_child(root, hud).unwrap();
    app.tree.set_position(hud_id, Vec2::new(10.0, 10.0));
    app.tree.set_z_index(hud_id, 10);

    // Signals
    app.signals.connect("score_up", |args| {
        if let Some(SignalArg::Int(score)) = args.first() {
            println!("[Game] Score: {}", score);
        }
    });

    app.signals.connect("game_over", |_| {
        println!("[Game] Game Over!");
    });

    println!("[Flappy Rust] 100% native Linux ELF binary running on Nodus Engine.");
    app.run()
}
