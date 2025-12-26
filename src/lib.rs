//! Lockframe - Headless video stabilization engine.
//!
//! Lockframe provides DaVinci Resolve–grade video stabilization through
//! a deterministic CLI and library API. Designed for automation, batch
//! processing, and pipeline integration.
//!
//! # Features
//!
//! - **Headless by default**: No GUI, all functionality via CLI or API
//! - **Deterministic output**: Same input produces identical output
//! - **Automation first**: Designed for scripts, cron, CI pipelines
//! - **Sensible defaults**: Zero flags required for acceptable results
//! - **Editor-grade quality**: Matches DaVinci Resolve stabilization
//!
//! # Quick Start
//!
//! ```bash
//! # Basic usage
//! lockframe input.mp4 output.mp4
//!
//! # Batch processing
//! lockframe ./raw/*.mp4 ./stabilized/
//! ```

pub mod cli;
pub mod error;
pub mod stabilizer;
pub mod video;

// Phase 6: Pipeline/Batch
// pub mod pipeline;

pub use error::{Error, ExitCode, Result};
pub use stabilizer::{Stabilizer, StabilizerConfig, Trajectory, TrajectoryStats, Transform};
pub use video::{Frame, VideoMetadata, VideoReader, VideoWriter};

/// Library version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Application name for logging.
pub const APP_NAME: &str = "lockframe";
