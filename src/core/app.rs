use crate::core::{SignalBus, Time};
use crate::input::InputMap;
use crate::render::{Canvas, Color, TerminalRenderer, WindowManager};
use crate::scene::{Node, NodeId, SceneTree};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineMode {
    Window,
    Terminal,
    Headless,
}

pub struct App {
    pub tree: SceneTree,
    pub input: InputMap,
    pub time: Time,
    pub signals: SignalBus,
    pub canvas: Canvas,
    pub mode: EngineMode,
    window: WindowManager,
    terminal: TerminalRenderer,
    pub clear_color: Color,
    pub skip_auto_clear: bool,
    pub max_frames: Option<u64>,
}

impl App {
    pub fn new(title: &str, width: usize, height: usize, mode: EngineMode) -> Self {
        let terminal_w = 80;
        let terminal_h = 36;

        Self {
            tree: SceneTree::new(),
            input: InputMap::new(),
            time: Time::new(),
            signals: SignalBus::new(),
            canvas: Canvas::new(width, height),
            mode,
            window: WindowManager::new(title, width, height),
            terminal: TerminalRenderer::new(terminal_w, terminal_h),
            clear_color: Color::DARK_GRAY,
            skip_auto_clear: false,
            max_frames: None,
        }
    }

    pub fn set_root<N: Node + 'static>(&mut self, node: N) -> NodeId {
        self.tree.set_root(node)
    }

    pub fn add_child<N: Node + 'static>(&mut self, parent: NodeId, node: N) -> Option<NodeId> {
        self.tree.add_child(parent, node)
    }

    pub fn run(&mut self) -> Result<(), String> {
        // Initialize backend based on mode
        if self.mode == EngineMode::Window {
            if let Err(e) = self.window.init() {
                eprintln!("[Nodus] Window init failed: {}. Falling back to Terminal mode.", e);
                self.mode = EngineMode::Terminal;
            }
        }

        let physics_step = 1.0 / 60.0;
        let mut physics_accumulator = 0.0;

        let frame_duration = Duration::from_micros(16666); // ~60 FPS cap

        while self.should_continue() {
            let frame_start = std::time::Instant::now();
            let delta = self.time.update();

            // 1. Poll & Dispatch Input
            self.input.end_frame();
            if self.mode == EngineMode::Window {
                let events = self.window.poll_events();
                for ev in events {
                    self.input.handle_event(ev);
                    self.tree
                        .dispatch_input(&ev, &self.input, &self.time, &mut self.signals);
                }
            }

            // 2. Fixed Timestep Physics Process (clamped to prevent spiral of death on CPU)
            physics_accumulator += delta.min(0.05);
            let mut physics_steps = 0u32;
            while physics_accumulator >= physics_step && physics_steps < 3 {
                self.tree
                    .physics_process(&self.input, &self.time, &mut self.signals, physics_step);
                physics_accumulator -= physics_step;
                physics_steps += 1;
            }
            if physics_steps >= 3 {
                physics_accumulator = physics_accumulator.min(physics_step);
            }

            // 3. Variable Frame Process
            self.tree
                .process(&self.input, &self.time, &mut self.signals, delta);

            // 4. Render
            if let Some((nw, nh)) = self.canvas.take_pending_resize() {
                self.canvas.resize(nw, nh);
            }
            if !self.skip_auto_clear {
                self.canvas.clear(self.clear_color);
            }
            self.tree
                .draw(&self.input, &self.time, &mut self.signals, &mut self.canvas);

            // 5. Present
            match self.mode {
                EngineMode::Window => {
                    self.window.present(&self.canvas)?;
                }
                EngineMode::Terminal => {
                    let _ = self.terminal.render_to_terminal(&self.canvas);
                }
                EngineMode::Headless => {
                    // Headless runs simulation loop without presenting
                }
            }

            // Frame cap sleeping
            let elapsed = frame_start.elapsed();
            if elapsed < frame_duration {
                thread::sleep(frame_duration - elapsed);
            }
        }

        if self.mode == EngineMode::Terminal {
            TerminalRenderer::cleanup_terminal();
        }

        Ok(())
    }

    fn should_continue(&self) -> bool {
        if let Some(max) = self.max_frames {
            if self.time.frame_count() >= max {
                return false;
            }
        }

        match self.mode {
            EngineMode::Window => self.window.is_open(),
            EngineMode::Terminal | EngineMode::Headless => true,
        }
    }
}
