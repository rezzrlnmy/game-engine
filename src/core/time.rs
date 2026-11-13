use std::time::Instant;

#[derive(Debug)]
pub struct Time {
    start_time: Instant,
    last_frame_time: Instant,
    delta: f32,
    physics_delta: f32,
    total_time: f32,
    frame_count: u64,
    fps_counter: u32,
    fps_timer: f32,
    current_fps: u32,
}

impl Default for Time {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            start_time: now,
            last_frame_time: now,
            delta: 0.016667,
            physics_delta: 1.0 / 60.0,
            total_time: 0.0,
            frame_count: 0,
            fps_counter: 0,
            fps_timer: 0.0,
            current_fps: 60,
        }
    }
}

impl Time {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self) -> f32 {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_frame_time).as_secs_f32();
        self.last_frame_time = now;

        // Clamp delta to avoid huge physics spirals when lagging/debugging
        self.delta = elapsed.min(0.1);
        self.total_time += self.delta;
        self.frame_count += 1;

        self.fps_counter += 1;
        self.fps_timer += self.delta;
        if self.fps_timer >= 1.0 {
            self.current_fps = self.fps_counter;
            self.fps_counter = 0;
            self.fps_timer -= 1.0;
        }

        self.delta
    }

    #[inline]
    pub fn start_time(&self) -> Instant {
        self.start_time
    }

    #[inline]
    pub fn delta(&self) -> f32 {
        self.delta
    }

    #[inline]
    pub fn physics_delta(&self) -> f32 {
        self.physics_delta
    }

    #[inline]
    pub fn total_time(&self) -> f32 {
        self.total_time
    }

    #[inline]
    pub fn fps(&self) -> u32 {
        self.current_fps
    }

    #[inline]
    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }
}
