#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
    pub stiffness: f32,
    pub damping: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderMode {
    ActiveAnimation,
    Idle,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct FrameScheduler;

impl Spring {
    pub fn new(initial: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            stiffness,
            damping,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn snap_to(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    pub fn is_settled(&self) -> bool {
        (self.value - self.target).abs() < 0.0008 && self.velocity.abs() < 0.002
    }

    /// Advances spring physics. Returns `true` if still animating, `false` when settled.
    pub fn step(&mut self, dt: f32) -> bool {
        let clamped_dt = dt.clamp(0.0, 0.05);
        if clamped_dt <= 0.0 {
            return !self.is_settled();
        }

        // Sub-step to guarantee numerical stability even on slow/stuttered frames
        let substeps = ((clamped_dt / (1.0 / 240.0)).ceil() as usize).clamp(1, 8);
        let h = clamped_dt / substeps as f32;
        for _ in 0..substeps {
            let displacement = self.value - self.target;
            let accel = -self.stiffness * displacement - self.damping * self.velocity;
            self.velocity += accel * h;
            self.value += self.velocity * h;
        }

        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}

impl FrameScheduler {
    pub fn next_mode(
        &self,
        any_spring_active: bool,
        pointer_moved: bool,
        telemetry_dirty: bool,
    ) -> RenderMode {
        if any_spring_active || pointer_moved || telemetry_dirty {
            RenderMode::ActiveAnimation
        } else {
            RenderMode::Idle
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spring_converges_to_target_without_overshoot_explosion() {
        let mut s = Spring::new(0.0, 260.0, 28.0);
        s.set_target(1.0);
        assert!(!s.is_settled());

        // Simulate 120 Hz frames for up to 2 seconds
        let dt = 1.0 / 120.0;
        let mut settled_at = None;
        for frame in 0..240 {
            let active = s.step(dt);
            assert!(s.value.is_finite());
            assert!(
                s.value >= -0.2 && s.value <= 1.25,
                "spring exploded: {}",
                s.value
            );
            if !active {
                settled_at = Some(frame);
                break;
            }
        }

        assert!(settled_at.is_some(), "spring must settle within 2s");
        assert!(s.is_settled());
        assert!((s.value - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_frame_scheduler_enters_idle_when_springs_settle() {
        let sched = FrameScheduler;
        assert_eq!(
            sched.next_mode(true, false, false),
            RenderMode::ActiveAnimation
        );
        assert_eq!(
            sched.next_mode(false, true, false),
            RenderMode::ActiveAnimation
        );
        assert_eq!(
            sched.next_mode(false, false, true),
            RenderMode::ActiveAnimation
        );
        assert_eq!(sched.next_mode(false, false, false), RenderMode::Idle);
    }
}
