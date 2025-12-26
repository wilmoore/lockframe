//! Video metadata extraction and representation.

use std::path::Path;

use ffmpeg_next::format::context::Input;
use ffmpeg_next::media::Type;
use ffmpeg_next::Rational;

use crate::error::{Error, Result};

/// Video stream metadata.
#[derive(Debug, Clone)]
pub struct VideoMetadata {
    /// Video width in pixels
    pub width: u32,
    /// Video height in pixels
    pub height: u32,
    /// Frame rate as a rational number
    pub frame_rate: Rational,
    /// Duration in seconds
    pub duration_secs: f64,
    /// Total number of frames (estimated)
    pub frame_count: u64,
    /// Video codec name
    pub codec: String,
    /// Pixel format
    pub pixel_format: String,
    /// Video stream index
    pub video_stream_index: usize,
    /// Audio stream index (if present)
    pub audio_stream_index: Option<usize>,
    /// Time base for the video stream
    pub time_base: Rational,
}

impl VideoMetadata {
    /// Extract metadata from a video file.
    pub fn from_path<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref();
        let input = ffmpeg_next::format::input(path).map_err(|e| {
            Error::InvalidInput(format!("Cannot open '{}': {}", path.display(), e))
        })?;

        Self::from_input(&input, path)
    }

    /// Extract metadata from an open input context.
    pub(crate) fn from_input(input: &Input, path: &Path) -> Result<Self> {
        // Find video stream
        let video_stream = input
            .streams()
            .best(Type::Video)
            .ok_or_else(|| Error::InvalidInput(format!(
                "No video stream found in '{}'",
                path.display()
            )))?;

        let video_stream_index = video_stream.index();

        // Get decoder to access codec parameters
        let decoder = ffmpeg_next::codec::context::Context::from_parameters(video_stream.parameters())
            .map_err(|e| Error::InvalidInput(format!("Cannot create decoder context: {e}")))?
            .decoder()
            .video()
            .map_err(|e| Error::InvalidInput(format!("Cannot create video decoder: {e}")))?;

        // Find audio stream (optional)
        let audio_stream_index = input
            .streams()
            .best(Type::Audio)
            .map(|s| s.index());

        // Calculate frame rate
        let frame_rate = video_stream.avg_frame_rate();

        // Calculate duration
        let duration_secs = if input.duration() > 0 {
            input.duration() as f64 / f64::from(ffmpeg_next::ffi::AV_TIME_BASE)
        } else {
            0.0
        };

        // Estimate frame count
        let frame_count = if frame_rate.numerator() > 0 && frame_rate.denominator() > 0 {
            let fps = f64::from(frame_rate.numerator()) / f64::from(frame_rate.denominator());
            (duration_secs * fps).round() as u64
        } else {
            0
        };

        // Get codec name
        let codec = decoder
            .codec()
            .map(|c| c.name().to_string())
            .unwrap_or_else(|| "unknown".to_string());

        // Get pixel format
        let pixel_format = format!("{:?}", decoder.format());

        Ok(Self {
            width: decoder.width(),
            height: decoder.height(),
            frame_rate,
            duration_secs,
            frame_count,
            codec,
            pixel_format,
            video_stream_index,
            audio_stream_index,
            time_base: video_stream.time_base(),
        })
    }

    /// Get frames per second as f64.
    pub fn fps(&self) -> f64 {
        if self.frame_rate.denominator() == 0 {
            0.0
        } else {
            f64::from(self.frame_rate.numerator()) / f64::from(self.frame_rate.denominator())
        }
    }

    /// Get aspect ratio as f64.
    pub fn aspect_ratio(&self) -> f64 {
        if self.height == 0 {
            0.0
        } else {
            self.width as f64 / self.height as f64
        }
    }
}

impl std::fmt::Display for VideoMetadata {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}x{} @ {:.2} fps, {:.2}s (~{} frames), codec: {}",
            self.width,
            self.height,
            self.fps(),
            self.duration_secs,
            self.frame_count,
            self.codec
        )
    }
}
