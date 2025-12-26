//! 2D transformation representation and operations.

use crate::error::Result;
use crate::video::Frame;

/// A 2D affine transformation.
///
/// Represents translation, rotation, and scale for frame stabilization.
/// Uses a simplified model: dx, dy (translation), da (rotation), ds (scale).
#[derive(Debug, Clone, Copy, Default)]
pub struct Transform {
    /// Translation in X (pixels)
    pub dx: f64,
    /// Translation in Y (pixels)
    pub dy: f64,
    /// Rotation angle (radians)
    pub da: f64,
    /// Scale factor (1.0 = no change)
    pub ds: f64,
}

impl Transform {
    /// Create a new transform.
    pub fn new(dx: f64, dy: f64, da: f64, ds: f64) -> Self {
        Self { dx, dy, da, ds }
    }

    /// Create an identity transform (no change).
    pub fn identity() -> Self {
        Self {
            dx: 0.0,
            dy: 0.0,
            da: 0.0,
            ds: 1.0,
        }
    }

    /// Combine this transform with another (this * other).
    pub fn compose(&self, other: &Transform) -> Self {
        Self {
            dx: self.dx + other.dx,
            dy: self.dy + other.dy,
            da: self.da + other.da,
            ds: self.ds * other.ds,
        }
    }

    /// Get the inverse transform.
    pub fn inverse(&self) -> Self {
        let inv_scale = if self.ds.abs() > 1e-10 {
            1.0 / self.ds
        } else {
            1.0
        };

        Self {
            dx: -self.dx,
            dy: -self.dy,
            da: -self.da,
            ds: inv_scale,
        }
    }

    /// Interpolate between this transform and another.
    ///
    /// t = 0.0 returns self, t = 1.0 returns other.
    pub fn lerp(&self, other: &Transform, t: f64) -> Self {
        Self {
            dx: self.dx + (other.dx - self.dx) * t,
            dy: self.dy + (other.dy - self.dy) * t,
            da: self.da + (other.da - self.da) * t,
            ds: self.ds + (other.ds - self.ds) * t,
        }
    }

    /// Scale the transform by a factor.
    pub fn scale(&self, factor: f64) -> Self {
        Self {
            dx: self.dx * factor,
            dy: self.dy * factor,
            da: self.da * factor,
            ds: 1.0 + (self.ds - 1.0) * factor,
        }
    }

    /// Apply this transform to a frame.
    pub fn apply(&self, frame: &Frame) -> Result<Frame> {
        let width = frame.width as usize;
        let height = frame.height as usize;
        let cx = width as f64 / 2.0;
        let cy = height as f64 / 2.0;

        let cos_a = self.da.cos();
        let sin_a = self.da.sin();

        let mut output = vec![0u8; frame.data.len()];

        // Apply inverse transform to find source pixels
        for y in 0..height {
            for x in 0..width {
                // Center the coordinates
                let px = x as f64 - cx;
                let py = y as f64 - cy;

                // Apply inverse rotation and scale
                let inv_scale = if self.ds.abs() > 1e-10 {
                    1.0 / self.ds
                } else {
                    1.0
                };

                let rx = (px * cos_a + py * sin_a) * inv_scale;
                let ry = (-px * sin_a + py * cos_a) * inv_scale;

                // Apply inverse translation and uncenter
                let src_x = rx - self.dx + cx;
                let src_y = ry - self.dy + cy;

                // Bilinear interpolation
                if src_x >= 0.0
                    && src_x < (width - 1) as f64
                    && src_y >= 0.0
                    && src_y < (height - 1) as f64
                {
                    let x0 = src_x.floor() as usize;
                    let y0 = src_y.floor() as usize;
                    let x1 = x0 + 1;
                    let y1 = y0 + 1;

                    let fx = src_x - x0 as f64;
                    let fy = src_y - y0 as f64;

                    for c in 0..3 {
                        let p00 = frame.data[(y0 * width + x0) * 3 + c] as f64;
                        let p10 = frame.data[(y0 * width + x1) * 3 + c] as f64;
                        let p01 = frame.data[(y1 * width + x0) * 3 + c] as f64;
                        let p11 = frame.data[(y1 * width + x1) * 3 + c] as f64;

                        let top = p00 * (1.0 - fx) + p10 * fx;
                        let bottom = p01 * (1.0 - fx) + p11 * fx;
                        let value = top * (1.0 - fy) + bottom * fy;

                        output[(y * width + x) * 3 + c] = value.clamp(0.0, 255.0) as u8;
                    }
                }
                // else: leave as black (0)
            }
        }

        Ok(Frame {
            width: frame.width,
            height: frame.height,
            pts: frame.pts,
            index: frame.index,
            data: output,
        })
    }

    /// Get the magnitude of this transform (for filtering/thresholding).
    pub fn magnitude(&self) -> f64 {
        (self.dx * self.dx + self.dy * self.dy).sqrt()
            + self.da.abs() * 100.0 // Scale rotation to be comparable
            + (self.ds - 1.0).abs() * 100.0 // Scale change to be comparable
    }
}

impl std::ops::Add for Transform {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            dx: self.dx + other.dx,
            dy: self.dy + other.dy,
            da: self.da + other.da,
            ds: self.ds + other.ds - 1.0, // Combine scales additively
        }
    }
}

impl std::ops::Sub for Transform {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self {
            dx: self.dx - other.dx,
            dy: self.dy - other.dy,
            da: self.da - other.da,
            ds: self.ds - other.ds + 1.0,
        }
    }
}

impl std::fmt::Display for Transform {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Transform(dx={:.2}, dy={:.2}, da={:.4}rad, ds={:.4})",
            self.dx, self.dy, self.da, self.ds
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_identity() {
        let t = Transform::identity();
        assert_eq!(t.dx, 0.0);
        assert_eq!(t.dy, 0.0);
        assert_eq!(t.da, 0.0);
        assert_eq!(t.ds, 1.0);
    }

    #[test]
    fn test_compose() {
        let t1 = Transform::new(10.0, 5.0, 0.0, 1.0);
        let t2 = Transform::new(20.0, 10.0, 0.0, 1.0);
        let composed = t1.compose(&t2);

        assert_eq!(composed.dx, 30.0);
        assert_eq!(composed.dy, 15.0);
    }

    #[test]
    fn test_inverse() {
        let t = Transform::new(10.0, -5.0, 0.1, 1.1);
        let inv = t.inverse();

        assert_eq!(inv.dx, -10.0);
        assert_eq!(inv.dy, 5.0);
        assert!((inv.da + 0.1).abs() < 1e-10);
    }

    #[test]
    fn test_lerp() {
        let t1 = Transform::new(0.0, 0.0, 0.0, 1.0);
        let t2 = Transform::new(10.0, 20.0, 1.0, 2.0);

        let mid = t1.lerp(&t2, 0.5);
        assert_eq!(mid.dx, 5.0);
        assert_eq!(mid.dy, 10.0);
        assert_eq!(mid.da, 0.5);
        assert_eq!(mid.ds, 1.5);
    }

    #[test]
    fn test_scale() {
        let t = Transform::new(10.0, 20.0, 0.2, 1.1);
        let scaled = t.scale(0.5);

        assert_eq!(scaled.dx, 5.0);
        assert_eq!(scaled.dy, 10.0);
        assert_eq!(scaled.da, 0.1);
        assert!((scaled.ds - 1.05).abs() < 1e-10);
    }

    #[test]
    fn test_apply_identity() {
        let frame = Frame {
            width: 4,
            height: 4,
            pts: Some(0),
            index: 0,
            data: vec![128u8; 48], // 4x4x3 gray
        };

        let t = Transform::identity();
        let result = t.apply(&frame).unwrap();

        // Identity should preserve center pixels
        assert_eq!(result.width, frame.width);
        assert_eq!(result.height, frame.height);
    }
}
