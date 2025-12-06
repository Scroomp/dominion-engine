//! Time management for frame timing and delta time calculation

use std::time::{Duration, Instant};

/// Tracks frame timing and provides delta time for game logic
pub struct Time {
    /// When the application started
    start_time: Instant,
    /// When the last frame started
    last_frame: Instant,
    /// Duration of the last frame
    delta: Duration,
    /// Frame counter
    frame_count: u64,
    /// Accumulated time for FPS calculation
    fps_accumulator: Duration,
    /// Frame count for FPS calculation
    fps_frame_count: u32,
    /// Current FPS (updated once per second)
    fps: f32,
}

impl Time {
    /// Create a new Time tracker
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            start_time: now,
            last_frame: now,
            delta: Duration::ZERO,
            frame_count: 0,
            fps_accumulator: Duration::ZERO,
            fps_frame_count: 0,
            fps: 0.0,
        }
    }
    
    /// Update timing - call once per frame at the start of the frame
    pub fn update(&mut self) {
        let now = Instant::now();
        self.delta = now - self.last_frame;
        self.last_frame = now;
        self.frame_count += 1;
        
        // Update FPS counter
        self.fps_accumulator += self.delta;
        self.fps_frame_count += 1;
        
        if self.fps_accumulator >= Duration::from_secs(1) {
            self.fps = self.fps_frame_count as f32 / self.fps_accumulator.as_secs_f32();
            self.fps_accumulator = Duration::ZERO;
            self.fps_frame_count = 0;
        }
    }
    
    /// Get the time since last frame in seconds
    pub fn delta_secs(&self) -> f32 {
        self.delta.as_secs_f32()
    }
    
    /// Get the time since last frame
    pub fn delta(&self) -> Duration {
        self.delta
    }
    
    /// Get total elapsed time since start
    pub fn elapsed(&self) -> Duration {
        self.start_time.elapsed()
    }
    
    /// Get total elapsed time in seconds
    pub fn elapsed_secs(&self) -> f32 {
        self.start_time.elapsed().as_secs_f32()
    }
    
    /// Get current frames per second (updated once per second)
    pub fn fps(&self) -> f32 {
        self.fps
    }
    
    /// Get total frame count
    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }
}

impl Default for Time {
    fn default() -> Self {
        Self::new()
    }
}
