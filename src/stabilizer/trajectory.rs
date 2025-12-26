//! Motion trajectory accumulation and smoothing.
//!
//! Builds a cumulative motion path from per-frame transforms and applies
//! Gaussian smoothing to create a stable camera trajectory.

use super::Transform;

/// Accumulated motion trajectory.
///
/// Represents the cumulative camera position over time,
/// derived from inter-frame transforms.
#[derive(Debug, Clone)]
pub struct Trajectory {
    /// Cumulative transforms (camera positions)
    positions: Vec<Transform>,
    /// Smoothed trajectory
    smoothed: Vec<Transform>,
}

impl Trajectory {
    /// Create an empty trajectory.
    pub fn new() -> Self {
        Self {
            positions: Vec::new(),
            smoothed: Vec::new(),
        }
    }

    /// Build trajectory from a sequence of inter-frame transforms.
    ///
    /// Each transform represents the motion from frame N to frame N+1.
    /// The trajectory accumulates these to get absolute camera positions.
    pub fn from_transforms(transforms: &[Transform]) -> Self {
        let mut positions = Vec::with_capacity(transforms.len());
        let mut cumulative = Transform::identity();

        for transform in transforms {
            cumulative = cumulative.compose(transform);
            positions.push(cumulative);
        }

        Self {
            positions,
            smoothed: Vec::new(),
        }
    }

    /// Apply Gaussian smoothing to the trajectory.
    ///
    /// Uses a moving average with Gaussian weights to smooth out
    /// high-frequency camera motion while preserving intentional movement.
    pub fn smooth(&mut self, radius: usize) {
        if self.positions.is_empty() {
            return;
        }

        let n = self.positions.len();
        self.smoothed = Vec::with_capacity(n);

        // Build Gaussian kernel
        let kernel = Self::gaussian_kernel(radius);
        let kernel_size = kernel.len();
        let half_kernel = kernel_size / 2;

        for i in 0..n {
            let mut sum_dx = 0.0;
            let mut sum_dy = 0.0;
            let mut sum_da = 0.0;
            let mut sum_ds = 0.0;
            let mut weight_sum = 0.0;

            for (k, &weight) in kernel.iter().enumerate() {
                let j = i as i64 + k as i64 - half_kernel as i64;

                // Mirror at boundaries
                let j = if j < 0 {
                    (-j) as usize
                } else if j >= n as i64 {
                    (2 * n as i64 - j - 2) as usize
                } else {
                    j as usize
                };

                let j = j.min(n - 1);
                let pos = &self.positions[j];

                sum_dx += pos.dx * weight;
                sum_dy += pos.dy * weight;
                sum_da += pos.da * weight;
                sum_ds += pos.ds * weight;
                weight_sum += weight;
            }

            self.smoothed.push(Transform::new(
                sum_dx / weight_sum,
                sum_dy / weight_sum,
                sum_da / weight_sum,
                sum_ds / weight_sum,
            ));
        }
    }

    /// Generate a Gaussian kernel for smoothing.
    fn gaussian_kernel(radius: usize) -> Vec<f64> {
        let size = 2 * radius + 1;
        let sigma = radius as f64 / 3.0;
        let mut kernel = Vec::with_capacity(size);

        for i in 0..size {
            let x = i as f64 - radius as f64;
            let weight = (-x * x / (2.0 * sigma * sigma)).exp();
            kernel.push(weight);
        }

        // Normalize
        let sum: f64 = kernel.iter().sum();
        for weight in &mut kernel {
            *weight /= sum;
        }

        kernel
    }

    /// Get the correction transform for a specific frame.
    ///
    /// The correction is the difference between the smoothed trajectory
    /// and the original trajectory, scaled by the strength parameter.
    pub fn get_correction(&self, frame_index: usize, strength: f32) -> Transform {
        if frame_index >= self.positions.len() || self.smoothed.is_empty() {
            return Transform::identity();
        }

        let original = &self.positions[frame_index];
        let smoothed = &self.smoothed[frame_index];

        // Correction = smoothed - original (we want to move to smoothed position)
        let correction = Transform::new(
            smoothed.dx - original.dx,
            smoothed.dy - original.dy,
            smoothed.da - original.da,
            smoothed.ds / original.ds, // Scale is multiplicative
        );

        // Apply strength scaling
        correction.scale(strength as f64)
    }

    /// Get the number of frames in the trajectory.
    pub fn len(&self) -> usize {
        self.positions.len()
    }

    /// Check if trajectory is empty.
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// Get the original (unsmoothed) positions.
    pub fn positions(&self) -> &[Transform] {
        &self.positions
    }

    /// Get the smoothed positions.
    pub fn smoothed(&self) -> &[Transform] {
        &self.smoothed
    }

    /// Get motion statistics for the trajectory.
    pub fn statistics(&self) -> TrajectoryStats {
        if self.positions.is_empty() {
            return TrajectoryStats::default();
        }

        let mut max_dx = 0.0f64;
        let mut max_dy = 0.0f64;
        let mut max_da = 0.0f64;
        let mut sum_dx = 0.0;
        let mut sum_dy = 0.0;

        for pos in &self.positions {
            max_dx = max_dx.max(pos.dx.abs());
            max_dy = max_dy.max(pos.dy.abs());
            max_da = max_da.max(pos.da.abs());
            sum_dx += pos.dx.abs();
            sum_dy += pos.dy.abs();
        }

        let n = self.positions.len() as f64;

        TrajectoryStats {
            frame_count: self.positions.len(),
            max_translation_x: max_dx,
            max_translation_y: max_dy,
            max_rotation: max_da,
            avg_translation_x: sum_dx / n,
            avg_translation_y: sum_dy / n,
        }
    }
}

impl Default for Trajectory {
    fn default() -> Self {
        Self::new()
    }
}

/// Statistics about the motion trajectory.
#[derive(Debug, Clone, Default)]
pub struct TrajectoryStats {
    pub frame_count: usize,
    pub max_translation_x: f64,
    pub max_translation_y: f64,
    pub max_rotation: f64,
    pub avg_translation_x: f64,
    pub avg_translation_y: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_trajectory() {
        let t = Trajectory::new();
        assert!(t.is_empty());
        assert_eq!(t.len(), 0);
    }

    #[test]
    fn test_from_transforms() {
        let transforms = vec![
            Transform::new(10.0, 5.0, 0.0, 1.0),
            Transform::new(10.0, 5.0, 0.0, 1.0),
            Transform::new(10.0, 5.0, 0.0, 1.0),
        ];

        let trajectory = Trajectory::from_transforms(&transforms);
        assert_eq!(trajectory.len(), 3);

        // Check cumulative positions
        let positions = trajectory.positions();
        assert_eq!(positions[0].dx, 10.0);
        assert_eq!(positions[1].dx, 20.0);
        assert_eq!(positions[2].dx, 30.0);
    }

    #[test]
    fn test_smoothing() {
        // Create trajectory with sudden motion
        let transforms = vec![
            Transform::new(0.0, 0.0, 0.0, 1.0),
            Transform::new(0.0, 0.0, 0.0, 1.0),
            Transform::new(50.0, 0.0, 0.0, 1.0), // Sudden jump
            Transform::new(0.0, 0.0, 0.0, 1.0),
            Transform::new(0.0, 0.0, 0.0, 1.0),
        ];

        let mut trajectory = Trajectory::from_transforms(&transforms);
        trajectory.smooth(2);

        // Smoothed trajectory should reduce the sudden jump
        let smoothed = trajectory.smoothed();
        assert!(!smoothed.is_empty());

        // The jump frame should have a smaller value in smoothed version
        // compared to the spike in original
        let original = trajectory.positions();
        assert!(smoothed[2].dx < original[2].dx);
    }

    #[test]
    fn test_correction() {
        let transforms = vec![
            Transform::new(10.0, 0.0, 0.0, 1.0),
            Transform::new(10.0, 0.0, 0.0, 1.0),
            Transform::new(100.0, 0.0, 0.0, 1.0), // Large motion
            Transform::new(10.0, 0.0, 0.0, 1.0),
            Transform::new(10.0, 0.0, 0.0, 1.0),
        ];

        let mut trajectory = Trajectory::from_transforms(&transforms);
        trajectory.smooth(2);

        // Get correction for the spike frame
        let correction = trajectory.get_correction(2, 1.0);

        // Correction should try to reduce the spike
        // (move camera back toward smoothed position)
        assert!(correction.dx.abs() > 0.0);
    }

    #[test]
    fn test_gaussian_kernel() {
        let kernel = Trajectory::gaussian_kernel(3);

        // Kernel should have 2*radius + 1 elements
        assert_eq!(kernel.len(), 7);

        // Kernel should sum to 1
        let sum: f64 = kernel.iter().sum();
        assert!((sum - 1.0).abs() < 1e-10);

        // Center should be maximum
        assert!(kernel[3] > kernel[0]);
        assert!(kernel[3] > kernel[6]);
    }

    #[test]
    fn test_statistics() {
        let transforms = vec![
            Transform::new(10.0, 5.0, 0.1, 1.0),
            Transform::new(-20.0, 10.0, -0.2, 1.0),
            Transform::new(15.0, -8.0, 0.15, 1.0),
        ];

        let trajectory = Trajectory::from_transforms(&transforms);
        let stats = trajectory.statistics();

        assert_eq!(stats.frame_count, 3);
        assert!(stats.max_translation_x > 0.0);
        assert!(stats.max_rotation > 0.0);
    }
}
