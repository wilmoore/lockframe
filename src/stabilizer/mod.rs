//! Video stabilization module.
//!
//! Provides motion estimation, trajectory smoothing, and frame transformation
//! for video stabilization.

mod motion;
mod trajectory;
mod transform;

pub use motion::MotionEstimator;
pub use trajectory::{Trajectory, TrajectoryStats};
pub use transform::Transform;

use crate::error::Result;
use crate::video::Frame;

/// Stabilizer configuration.
#[derive(Debug, Clone)]
pub struct StabilizerConfig {
    /// Stabilization strength (0.0 = none, 1.0 = full lock)
    pub strength: f32,
    /// Maximum features to track per frame
    pub max_features: usize,
    /// Feature quality threshold (0.0 - 1.0)
    pub feature_quality: f64,
    /// Minimum distance between features
    pub min_feature_distance: f64,
    /// Smoothing window radius (frames)
    pub smoothing_radius: usize,
}

impl Default for StabilizerConfig {
    fn default() -> Self {
        Self {
            strength: 1.0,
            max_features: 200,
            feature_quality: 0.01,
            min_feature_distance: 30.0,
            smoothing_radius: 30,
        }
    }
}

impl StabilizerConfig {
    /// Create config with specified strength.
    pub fn with_strength(strength: f32) -> Self {
        Self {
            strength,
            ..Default::default()
        }
    }
}

/// Video stabilizer.
///
/// Performs two-pass stabilization:
/// 1. First pass: Analyze motion and build trajectory
/// 2. Second pass: Apply smoothed corrections to frames
pub struct Stabilizer {
    config: StabilizerConfig,
    motion_estimator: MotionEstimator,
    trajectory: Trajectory,
}

impl Stabilizer {
    /// Create a new stabilizer with the given configuration.
    pub fn new(config: StabilizerConfig) -> Result<Self> {
        // Block size, search radius, and grid spacing for motion estimation
        let motion_estimator = MotionEstimator::new(
            16, // block_size
            32, // search_radius
            48, // grid_spacing
        )?;

        Ok(Self {
            config,
            motion_estimator,
            trajectory: Trajectory::new(),
        })
    }

    /// Create a stabilizer with default configuration.
    pub fn with_defaults() -> Result<Self> {
        Self::new(StabilizerConfig::default())
    }

    /// Analyze a frame and update the motion trajectory.
    ///
    /// Call this for each frame in sequence during the analysis pass.
    /// Returns the estimated transform from the previous frame.
    pub fn analyze_frame(&mut self, frame: &Frame) -> Result<Transform> {
        self.motion_estimator.estimate(frame)
    }

    /// Finalize analysis and compute smoothed trajectory.
    ///
    /// Call this after all frames have been analyzed.
    pub fn finalize_analysis(&mut self) -> Result<()> {
        // Get all transforms from motion estimator
        let transforms = self.motion_estimator.transforms();

        // Build and smooth trajectory
        self.trajectory = Trajectory::from_transforms(transforms);
        self.trajectory.smooth(self.config.smoothing_radius);

        Ok(())
    }

    /// Get the correction transform for a specific frame.
    ///
    /// Returns the transform needed to stabilize the frame.
    pub fn get_correction(&self, frame_index: usize) -> Transform {
        self.trajectory
            .get_correction(frame_index, self.config.strength)
    }

    /// Apply stabilization correction to a frame.
    pub fn stabilize_frame(&self, frame: &Frame, frame_index: usize) -> Result<Frame> {
        let correction = self.get_correction(frame_index);
        correction.apply(frame)
    }

    /// Get the number of analyzed frames.
    pub fn frame_count(&self) -> usize {
        self.motion_estimator.frame_count()
    }

    /// Get the trajectory for inspection.
    pub fn trajectory(&self) -> &Trajectory {
        &self.trajectory
    }

    /// Get configuration.
    pub fn config(&self) -> &StabilizerConfig {
        &self.config
    }
}
