//! Video frame abstraction.
//!
//! Provides a unified frame type that can be used across the pipeline,
//! independent of the underlying FFmpeg representation.

use ffmpeg_next::format::Pixel;
use ffmpeg_next::frame::Video as FfmpegFrame;
use ffmpeg_next::software::scaling::{Context as Scaler, Flags as ScalerFlags};

use crate::error::{Error, Result};

/// A video frame with pixel data in a consistent format.
///
/// Frames are stored in RGB24 format for easy manipulation during
/// the stabilization pipeline. Conversion to/from native formats
/// happens at read/write boundaries.
#[derive(Debug, Clone)]
pub struct Frame {
    /// Frame width in pixels
    pub width: u32,
    /// Frame height in pixels
    pub height: u32,
    /// Presentation timestamp (in stream time base units)
    pub pts: Option<i64>,
    /// Frame index (0-based)
    pub index: u64,
    /// RGB24 pixel data (width * height * 3 bytes)
    pub data: Vec<u8>,
}

impl Frame {
    /// Create a new frame with the given dimensions.
    ///
    /// Allocates a buffer for RGB24 pixel data, initialized to black.
    pub fn new(width: u32, height: u32) -> Self {
        let data = vec![0u8; (width * height * 3) as usize];
        Self {
            width,
            height,
            pts: None,
            index: 0,
            data,
        }
    }

    /// Create a frame from an FFmpeg video frame.
    ///
    /// Converts the frame to RGB24 format for processing.
    pub fn from_ffmpeg(frame: &FfmpegFrame, index: u64) -> Result<Self> {
        let width = frame.width();
        let height = frame.height();
        let src_format = frame.format();

        // Create scaler to convert to RGB24
        let mut scaler = Scaler::get(
            src_format,
            width,
            height,
            Pixel::RGB24,
            width,
            height,
            ScalerFlags::BILINEAR,
        )
        .map_err(|e| Error::Processing(format!("Cannot create frame scaler: {e}")))?;

        // Create output frame
        let mut rgb_frame = FfmpegFrame::empty();
        scaler
            .run(frame, &mut rgb_frame)
            .map_err(|e| Error::Processing(format!("Frame conversion failed: {e}")))?;

        // Copy pixel data
        let data = rgb_frame.data(0).to_vec();

        Ok(Self {
            width,
            height,
            pts: frame.pts(),
            index,
            data,
        })
    }

    /// Convert this frame to an FFmpeg video frame.
    ///
    /// The output frame will be in the specified pixel format.
    pub fn to_ffmpeg(&self, target_format: Pixel) -> Result<FfmpegFrame> {
        // Create RGB24 source frame
        let mut rgb_frame = FfmpegFrame::new(Pixel::RGB24, self.width, self.height);
        rgb_frame.data_mut(0).copy_from_slice(&self.data);

        if target_format == Pixel::RGB24 {
            if let Some(pts) = self.pts {
                rgb_frame.set_pts(Some(pts));
            }
            return Ok(rgb_frame);
        }

        // Create scaler to convert to target format
        let mut scaler = Scaler::get(
            Pixel::RGB24,
            self.width,
            self.height,
            target_format,
            self.width,
            self.height,
            ScalerFlags::BILINEAR,
        )
        .map_err(|e| Error::Processing(format!("Cannot create output scaler: {e}")))?;

        // Convert to target format
        let mut output_frame = FfmpegFrame::empty();
        scaler
            .run(&rgb_frame, &mut output_frame)
            .map_err(|e| Error::Processing(format!("Output conversion failed: {e}")))?;

        if let Some(pts) = self.pts {
            output_frame.set_pts(Some(pts));
        }

        Ok(output_frame)
    }

    /// Get a pixel value at the given coordinates.
    ///
    /// Returns (R, G, B) tuple. Panics if coordinates are out of bounds.
    #[inline]
    pub fn get_pixel(&self, x: u32, y: u32) -> (u8, u8, u8) {
        let idx = ((y * self.width + x) * 3) as usize;
        (self.data[idx], self.data[idx + 1], self.data[idx + 2])
    }

    /// Set a pixel value at the given coordinates.
    ///
    /// Panics if coordinates are out of bounds.
    #[inline]
    pub fn set_pixel(&mut self, x: u32, y: u32, r: u8, g: u8, b: u8) {
        let idx = ((y * self.width + x) * 3) as usize;
        self.data[idx] = r;
        self.data[idx + 1] = g;
        self.data[idx + 2] = b;
    }

    /// Get the stride (bytes per row) for this frame.
    #[inline]
    pub fn stride(&self) -> usize {
        (self.width * 3) as usize
    }

    /// Get a row of pixel data.
    #[inline]
    pub fn row(&self, y: u32) -> &[u8] {
        let start = (y * self.width * 3) as usize;
        let end = start + self.stride();
        &self.data[start..end]
    }

    /// Get a mutable row of pixel data.
    #[inline]
    pub fn row_mut(&mut self, y: u32) -> &mut [u8] {
        let start = (y * self.width * 3) as usize;
        let end = start + self.stride();
        &mut self.data[start..end]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_frame() {
        let frame = Frame::new(640, 480);
        assert_eq!(frame.width, 640);
        assert_eq!(frame.height, 480);
        assert_eq!(frame.data.len(), 640 * 480 * 3);
        assert!(frame.data.iter().all(|&b| b == 0));
    }

    #[test]
    fn test_pixel_access() {
        let mut frame = Frame::new(100, 100);

        // Set a pixel
        frame.set_pixel(50, 50, 255, 128, 64);

        // Get it back
        let (r, g, b) = frame.get_pixel(50, 50);
        assert_eq!(r, 255);
        assert_eq!(g, 128);
        assert_eq!(b, 64);
    }

    #[test]
    fn test_stride() {
        let frame = Frame::new(640, 480);
        assert_eq!(frame.stride(), 640 * 3);
    }

    #[test]
    fn test_row_access() {
        let mut frame = Frame::new(10, 10);
        frame.set_pixel(5, 3, 100, 150, 200);

        let row = frame.row(3);
        assert_eq!(row.len(), 30); // 10 pixels * 3 bytes
        assert_eq!(row[15], 100); // R
        assert_eq!(row[16], 150); // G
        assert_eq!(row[17], 200); // B
    }
}
