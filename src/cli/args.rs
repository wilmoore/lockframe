//! CLI argument definitions using clap derive macros.

use std::path::PathBuf;

use clap::{Parser, ValueEnum};

/// Headless video stabilization engine.
///
/// Lockframe provides DaVinci Resolve–grade video stabilization through
/// a deterministic CLI. Designed for automation, batch processing, and
/// pipeline integration.
#[derive(Parser, Debug)]
#[command(name = "lockframe")]
#[command(author, version, about, long_about = None)]
#[command(arg_required_else_help = true)]
pub struct Args {
    /// Input video file or glob pattern.
    ///
    /// Supports any format FFmpeg can decode. For batch processing,
    /// use glob patterns like "./raw/*.mp4".
    #[arg(value_name = "INPUT")]
    pub input: PathBuf,

    /// Output file or directory.
    ///
    /// For single files, specify the output path directly.
    /// For batch processing, specify a directory.
    /// If omitted, outputs to "<input>_stabilized.<ext>".
    #[arg(value_name = "OUTPUT")]
    pub output: Option<PathBuf>,

    /// Stabilization strength from 0.0 to 1.0.
    ///
    /// 1.0 = Camera Lock (removes all motion)
    /// 0.5 = Smooth Motion (reduces shake, preserves movement)
    /// 0.0 = No stabilization
    #[arg(short, long, default_value = "1.0", value_parser = parse_strength)]
    pub strength: f32,

    /// Crop mode for handling black borders.
    ///
    /// auto: Automatically crop and zoom to fill frame (default)
    /// none: Keep black borders visible
    #[arg(short, long, default_value = "auto", value_enum)]
    pub crop: CropMode,

    /// Output video codec.
    ///
    /// copy: Use same codec as input (default)
    /// h264: Re-encode with H.264
    /// h265: Re-encode with H.265/HEVC
    #[arg(short = 'f', long = "format", default_value = "copy", value_enum)]
    pub codec: OutputCodec,

    /// Encoding quality preset.
    ///
    /// fast: Quick encoding, larger file
    /// balanced: Good quality/speed tradeoff (default)
    /// quality: Best quality, slower encoding
    #[arg(short, long, default_value = "balanced", value_enum)]
    pub quality: QualityPreset,

    /// Overwrite existing output files.
    #[arg(long)]
    pub overwrite: bool,

    /// Show what would be done without processing.
    #[arg(long)]
    pub dry_run: bool,

    /// Increase output verbosity.
    ///
    /// -v: Info level
    /// -vv: Debug level
    /// -vvv: Trace level
    #[arg(short, long, action = clap::ArgAction::Count)]
    pub verbose: u8,
}

/// Crop mode for handling stabilization borders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CropMode {
    /// Automatically crop and zoom to fill frame
    Auto,
    /// Keep black borders visible
    None,
}

impl std::fmt::Display for CropMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CropMode::Auto => write!(f, "auto"),
            CropMode::None => write!(f, "none"),
        }
    }
}

/// Output video codec selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OutputCodec {
    /// Copy codec from input (no re-encoding)
    Copy,
    /// H.264/AVC
    H264,
    /// H.265/HEVC
    H265,
}

impl std::fmt::Display for OutputCodec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OutputCodec::Copy => write!(f, "copy"),
            OutputCodec::H264 => write!(f, "h264"),
            OutputCodec::H265 => write!(f, "h265"),
        }
    }
}

/// Encoding quality preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum QualityPreset {
    /// Quick encoding, larger file size
    Fast,
    /// Balanced quality and speed
    Balanced,
    /// Best quality, slower encoding
    Quality,
}

impl std::fmt::Display for QualityPreset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QualityPreset::Fast => write!(f, "fast"),
            QualityPreset::Balanced => write!(f, "balanced"),
            QualityPreset::Quality => write!(f, "quality"),
        }
    }
}

/// Parse and validate stabilization strength.
fn parse_strength(s: &str) -> Result<f32, String> {
    let strength: f32 = s
        .parse()
        .map_err(|_| format!("'{s}' is not a valid number"))?;

    if !(0.0..=1.0).contains(&strength) {
        return Err(format!(
            "strength must be between 0.0 and 1.0, got {strength}"
        ));
    }

    Ok(strength)
}

impl Args {
    /// Generate the output path based on input and optional output argument.
    pub fn output_path(&self) -> PathBuf {
        if let Some(ref output) = self.output {
            output.clone()
        } else {
            // Generate default: input_stabilized.ext
            let stem = self
                .input
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("output");
            let ext = self
                .input
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("mp4");

            self.input
                .parent()
                .unwrap_or(&PathBuf::from("."))
                .join(format!("{stem}_stabilized.{ext}"))
        }
    }

    /// Get the log level based on verbosity flags.
    pub fn log_level(&self) -> tracing::Level {
        match self.verbose {
            0 => tracing::Level::WARN,
            1 => tracing::Level::INFO,
            2 => tracing::Level::DEBUG,
            _ => tracing::Level::TRACE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_strength_valid() {
        assert_eq!(parse_strength("0.0").unwrap(), 0.0);
        assert_eq!(parse_strength("0.5").unwrap(), 0.5);
        assert_eq!(parse_strength("1.0").unwrap(), 1.0);
    }

    #[test]
    fn parse_strength_invalid() {
        assert!(parse_strength("-0.1").is_err());
        assert!(parse_strength("1.1").is_err());
        assert!(parse_strength("abc").is_err());
    }

    #[test]
    fn output_path_generation() {
        let args = Args {
            input: PathBuf::from("/path/to/video.mp4"),
            output: None,
            strength: 1.0,
            crop: CropMode::Auto,
            codec: OutputCodec::Copy,
            quality: QualityPreset::Balanced,
            overwrite: false,
            dry_run: false,
            verbose: 0,
        };

        assert_eq!(
            args.output_path(),
            PathBuf::from("/path/to/video_stabilized.mp4")
        );
    }

    #[test]
    fn output_path_explicit() {
        let args = Args {
            input: PathBuf::from("input.mp4"),
            output: Some(PathBuf::from("custom_output.mp4")),
            strength: 1.0,
            crop: CropMode::Auto,
            codec: OutputCodec::Copy,
            quality: QualityPreset::Balanced,
            overwrite: false,
            dry_run: false,
            verbose: 0,
        };

        assert_eq!(args.output_path(), PathBuf::from("custom_output.mp4"));
    }

    #[test]
    fn log_level_from_verbosity() {
        let mut args = Args {
            input: PathBuf::from("test.mp4"),
            output: None,
            strength: 1.0,
            crop: CropMode::Auto,
            codec: OutputCodec::Copy,
            quality: QualityPreset::Balanced,
            overwrite: false,
            dry_run: false,
            verbose: 0,
        };

        assert_eq!(args.log_level(), tracing::Level::WARN);
        args.verbose = 1;
        assert_eq!(args.log_level(), tracing::Level::INFO);
        args.verbose = 2;
        assert_eq!(args.log_level(), tracing::Level::DEBUG);
        args.verbose = 3;
        assert_eq!(args.log_level(), tracing::Level::TRACE);
    }
}
