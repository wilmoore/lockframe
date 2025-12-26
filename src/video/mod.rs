//! Video I/O module for Lockframe.
//!
//! Provides video reading, writing, and frame manipulation using FFmpeg bindings.
//! Handles codec detection, audio passthrough, and metadata preservation.

mod frame;
mod metadata;
mod reader;
mod writer;

pub use frame::Frame;
pub use metadata::VideoMetadata;
pub use reader::VideoReader;
pub use writer::VideoWriter;

use crate::error::{Error, Result};

/// Initialize FFmpeg library.
///
/// Must be called once before using any video operations.
/// Safe to call multiple times.
pub fn init() -> Result<()> {
    ffmpeg_next::init().map_err(|e| Error::Other(format!("FFmpeg init failed: {e}")))?;
    Ok(())
}
