//! Motion estimation using block matching.
//!
//! Uses a simple but effective block-matching algorithm to track motion
//! between consecutive frames and estimate camera motion.

use super::Transform;
use crate::error::Result;
use crate::video::Frame;

/// Motion estimator using block matching.
///
/// Tracks motion between consecutive frames to estimate
/// the inter-frame camera motion using a grid-based approach.
pub struct MotionEstimator {
    /// Block size for matching (pixels)
    block_size: usize,
    /// Search radius for block matching (pixels)
    search_radius: usize,
    /// Grid spacing between sample points
    grid_spacing: usize,
    /// Previous frame (grayscale)
    prev_gray: Option<Vec<u8>>,
    /// Previous frame dimensions
    prev_width: u32,
    prev_height: u32,
    /// Accumulated transforms
    transforms: Vec<Transform>,
    /// Frame counter
    frame_count: usize,
}

impl MotionEstimator {
    /// Create a new motion estimator.
    pub fn new(block_size: usize, search_radius: usize, grid_spacing: usize) -> Result<Self> {
        Ok(Self {
            block_size,
            search_radius,
            grid_spacing,
            prev_gray: None,
            prev_width: 0,
            prev_height: 0,
            transforms: Vec::new(),
            frame_count: 0,
        })
    }

    /// Create with default settings.
    pub fn with_defaults() -> Result<Self> {
        Self::new(16, 32, 48)
    }

    /// Estimate motion from the previous frame to the current frame.
    ///
    /// Returns the transform representing the camera motion.
    /// For the first frame, returns an identity transform.
    pub fn estimate(&mut self, frame: &Frame) -> Result<Transform> {
        // Convert frame to grayscale
        let gray = Self::to_grayscale(frame);

        // First frame - just store it
        if self.prev_gray.is_none() {
            self.prev_gray = Some(gray);
            self.prev_width = frame.width;
            self.prev_height = frame.height;
            self.frame_count = 1;

            let transform = Transform::identity();
            self.transforms.push(transform);
            return Ok(transform);
        }

        let prev_gray = self.prev_gray.as_ref().unwrap();

        // Find motion vectors using block matching
        let motion_vectors = self.find_motion_vectors(
            prev_gray,
            &gray,
            self.prev_width as usize,
            self.prev_height as usize,
        );

        // Estimate transform from motion vectors
        let transform = if motion_vectors.len() >= 4 {
            self.estimate_transform(&motion_vectors)
        } else {
            tracing::warn!(
                frame = self.frame_count,
                vectors = motion_vectors.len(),
                "Insufficient motion vectors, assuming no motion"
            );
            Transform::identity()
        };

        // Update state
        self.prev_gray = Some(gray);
        self.prev_width = frame.width;
        self.prev_height = frame.height;
        self.frame_count += 1;
        self.transforms.push(transform);

        Ok(transform)
    }

    /// Convert RGB frame to grayscale.
    fn to_grayscale(frame: &Frame) -> Vec<u8> {
        let mut gray = Vec::with_capacity((frame.width * frame.height) as usize);

        for i in 0..(frame.width * frame.height) as usize {
            let idx = i * 3;
            let r = frame.data[idx] as f32;
            let g = frame.data[idx + 1] as f32;
            let b = frame.data[idx + 2] as f32;
            // Standard luminance conversion
            let lum = (0.299 * r + 0.587 * g + 0.114 * b) as u8;
            gray.push(lum);
        }

        gray
    }

    /// Find motion vectors using block matching on a grid.
    fn find_motion_vectors(
        &self,
        prev: &[u8],
        curr: &[u8],
        width: usize,
        height: usize,
    ) -> Vec<MotionVector> {
        let mut vectors = Vec::new();

        let half_block = self.block_size / 2;
        let margin = self.search_radius + half_block;

        // Sample points on a grid
        let mut y = margin;
        while y < height - margin {
            let mut x = margin;
            while x < width - margin {
                if let Some(mv) = self.match_block(prev, curr, x, y, width) {
                    vectors.push(mv);
                }
                x += self.grid_spacing;
            }
            y += self.grid_spacing;
        }

        vectors
    }

    /// Match a single block and find the best motion vector.
    fn match_block(
        &self,
        prev: &[u8],
        curr: &[u8],
        cx: usize,
        cy: usize,
        width: usize,
    ) -> Option<MotionVector> {
        let half_block = self.block_size / 2;
        let mut best_dx = 0i32;
        let mut best_dy = 0i32;
        let mut best_sad = u32::MAX;

        // Search in a window around the center position
        for dy in -(self.search_radius as i32)..=(self.search_radius as i32) {
            for dx in -(self.search_radius as i32)..=(self.search_radius as i32) {
                let sad = self.compute_sad(
                    prev,
                    curr,
                    cx,
                    cy,
                    (cx as i32 + dx) as usize,
                    (cy as i32 + dy) as usize,
                    width,
                );

                if sad < best_sad {
                    best_sad = sad;
                    best_dx = dx;
                    best_dy = dy;
                }
            }
        }

        // Filter out poor matches (high SAD indicates no good match)
        let block_pixels = (self.block_size * self.block_size) as u32;
        let avg_error = best_sad / block_pixels;

        if avg_error < 30 {
            Some(MotionVector {
                x: cx as f64,
                y: cy as f64,
                dx: best_dx as f64,
                dy: best_dy as f64,
            })
        } else {
            None
        }
    }

    /// Compute Sum of Absolute Differences between two blocks.
    fn compute_sad(
        &self,
        prev: &[u8],
        curr: &[u8],
        px: usize,
        py: usize,
        cx: usize,
        cy: usize,
        width: usize,
    ) -> u32 {
        let half_block = self.block_size / 2;
        let mut sad = 0u32;

        for by in 0..self.block_size {
            for bx in 0..self.block_size {
                let prev_x = px - half_block + bx;
                let prev_y = py - half_block + by;
                let curr_x = cx - half_block + bx;
                let curr_y = cy - half_block + by;

                let prev_idx = prev_y * width + prev_x;
                let curr_idx = curr_y * width + curr_x;

                let diff = (prev[prev_idx] as i32 - curr[curr_idx] as i32).unsigned_abs();
                sad += diff;
            }
        }

        sad
    }

    /// Estimate global transform from motion vectors using least squares.
    fn estimate_transform(&self, vectors: &[MotionVector]) -> Transform {
        if vectors.is_empty() {
            return Transform::identity();
        }

        // Use RANSAC-like approach: find median motion
        let mut dx_vals: Vec<f64> = vectors.iter().map(|v| v.dx).collect();
        let mut dy_vals: Vec<f64> = vectors.iter().map(|v| v.dy).collect();

        dx_vals.sort_by(|a, b| a.partial_cmp(b).unwrap());
        dy_vals.sort_by(|a, b| a.partial_cmp(b).unwrap());

        let n = vectors.len();
        let median_dx = dx_vals[n / 2];
        let median_dy = dy_vals[n / 2];

        // Filter outliers (keep vectors within 2 std devs of median)
        let filtered: Vec<&MotionVector> = vectors
            .iter()
            .filter(|v| {
                let ddx = (v.dx - median_dx).abs();
                let ddy = (v.dy - median_dy).abs();
                ddx < 20.0 && ddy < 20.0
            })
            .collect();

        if filtered.len() < 4 {
            return Transform::new(median_dx, median_dy, 0.0, 1.0);
        }

        // Compute center of mass for rotation estimation
        let cx: f64 = filtered.iter().map(|v| v.x).sum::<f64>() / filtered.len() as f64;
        let cy: f64 = filtered.iter().map(|v| v.y).sum::<f64>() / filtered.len() as f64;

        // Estimate rotation using motion vectors
        let mut sum_angle = 0.0;
        let mut angle_count = 0;

        for v in &filtered {
            let rx = v.x - cx;
            let ry = v.y - cy;
            let r = (rx * rx + ry * ry).sqrt();

            if r > 50.0 {
                // Use points away from center for rotation
                let theta_before = ry.atan2(rx);
                let theta_after = (ry + v.dy).atan2(rx + v.dx);
                let dtheta = theta_after - theta_before;

                // Normalize angle
                let dtheta = if dtheta > std::f64::consts::PI {
                    dtheta - 2.0 * std::f64::consts::PI
                } else if dtheta < -std::f64::consts::PI {
                    dtheta + 2.0 * std::f64::consts::PI
                } else {
                    dtheta
                };

                sum_angle += dtheta;
                angle_count += 1;
            }
        }

        let da = if angle_count > 0 {
            sum_angle / angle_count as f64
        } else {
            0.0
        };

        // Use median translation
        let dx: f64 = filtered.iter().map(|v| v.dx).sum::<f64>() / filtered.len() as f64;
        let dy: f64 = filtered.iter().map(|v| v.dy).sum::<f64>() / filtered.len() as f64;

        Transform::new(dx, dy, da, 1.0)
    }

    /// Get all accumulated transforms.
    pub fn transforms(&self) -> &[Transform] {
        &self.transforms
    }

    /// Get the number of frames processed.
    pub fn frame_count(&self) -> usize {
        self.frame_count
    }

    /// Reset the estimator state.
    pub fn reset(&mut self) {
        self.prev_gray = None;
        self.prev_width = 0;
        self.prev_height = 0;
        self.transforms.clear();
        self.frame_count = 0;
    }
}

/// A motion vector from block matching.
#[derive(Debug, Clone, Copy)]
struct MotionVector {
    /// Source X position
    x: f64,
    /// Source Y position
    y: f64,
    /// Motion in X
    dx: f64,
    /// Motion in Y
    dy: f64,
}

impl std::fmt::Debug for MotionEstimator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MotionEstimator")
            .field("block_size", &self.block_size)
            .field("search_radius", &self.search_radius)
            .field("grid_spacing", &self.grid_spacing)
            .field("frame_count", &self.frame_count)
            .field("transforms", &self.transforms.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_frame(width: u32, height: u32, offset: u8) -> Frame {
        let data: Vec<u8> = (0..(width * height * 3))
            .map(|i| ((i as u8).wrapping_add(offset)) % 255)
            .collect();

        Frame {
            width,
            height,
            pts: Some(0),
            index: 0,
            data,
        }
    }

    #[test]
    fn test_motion_estimator_creation() {
        let estimator = MotionEstimator::with_defaults().unwrap();
        assert_eq!(estimator.frame_count(), 0);
    }

    #[test]
    fn test_first_frame_identity() {
        let mut estimator = MotionEstimator::with_defaults().unwrap();
        let frame = create_test_frame(320, 240, 0);

        let transform = estimator.estimate(&frame).unwrap();
        assert_eq!(transform.dx, 0.0);
        assert_eq!(transform.dy, 0.0);
        assert_eq!(estimator.frame_count(), 1);
    }

    #[test]
    fn test_to_grayscale() {
        let frame = Frame {
            width: 2,
            height: 2,
            pts: Some(0),
            index: 0,
            data: vec![
                255, 0, 0, // Red
                0, 255, 0, // Green
                0, 0, 255, // Blue
                128, 128, 128, // Gray
            ],
        };

        let gray = MotionEstimator::to_grayscale(&frame);
        assert_eq!(gray.len(), 4);
        // Red: 0.299 * 255 = 76
        assert!((gray[0] as i32 - 76).abs() < 2);
        // Green: 0.587 * 255 = 150
        assert!((gray[1] as i32 - 150).abs() < 2);
        // Blue: 0.114 * 255 = 29
        assert!((gray[2] as i32 - 29).abs() < 2);
        // Gray: 128
        assert!((gray[3] as i32 - 128).abs() < 2);
    }
}
