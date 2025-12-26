//! Lockframe CLI entry point.
//!
//! This is the main entry point for the lockframe command-line tool.

use std::path::{Path, PathBuf};
use std::process::ExitCode as StdExitCode;

use clap::Parser;
use glob::glob;
use tracing::{debug, error, info, warn};
use tracing_subscriber::EnvFilter;

use lockframe::cli::Args;
use lockframe::error::ExitCode;
use lockframe::stabilizer::{Stabilizer, StabilizerConfig};
use lockframe::video::{self, Frame, VideoReader, VideoWriter};
use lockframe::APP_NAME;

fn main() -> StdExitCode {
    let args = Args::parse();

    // Initialize logging
    init_logging(args.log_level());

    // Run the application
    match run(&args) {
        Ok(()) => StdExitCode::from(ExitCode::Success as u8),
        Err(e) => {
            let exit_code = ExitCode::from(&e);
            error!("{e}");
            StdExitCode::from(exit_code as u8)
        }
    }
}

/// Initialize the logging subsystem.
fn init_logging(level: tracing::Level) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(level.as_str()));

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .with_writer(std::io::stderr)
        .init();
}

/// Check if a path string contains glob wildcards.
fn is_glob_pattern(path: &Path) -> bool {
    let s = path.to_string_lossy();
    s.contains('*') || s.contains('?') || s.contains('[')
}

/// Expand a glob pattern to a list of matching files.
fn expand_glob(pattern: &Path) -> lockframe::Result<Vec<PathBuf>> {
    let pattern_str = pattern.to_string_lossy();
    let paths: Vec<PathBuf> = glob(&pattern_str)
        .map_err(|e| lockframe::Error::Processing(format!("Invalid glob pattern: {e}")))?
        .filter_map(|entry| entry.ok())
        .filter(|p| p.is_file())
        .collect();

    if paths.is_empty() {
        return Err(lockframe::Error::InputNotFound(pattern.to_path_buf()));
    }

    Ok(paths)
}

/// Generate output path for batch processing.
fn batch_output_path(input: &Path, output_dir: &Path) -> PathBuf {
    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
    let ext = input.extension().unwrap_or_default().to_string_lossy();
    output_dir.join(format!("{stem}_stabilized.{ext}"))
}

/// Main application logic.
fn run(args: &Args) -> lockframe::Result<()> {
    let input = &args.input;

    // Determine if this is batch mode (glob pattern or output is directory)
    let is_batch = is_glob_pattern(input) || args.output.as_ref().map(|p| p.is_dir()).unwrap_or(false);

    if is_batch {
        run_batch(args)
    } else {
        run_single(args, input, &args.output_path())
    }
}

/// Run batch processing for multiple files.
fn run_batch(args: &Args) -> lockframe::Result<()> {
    // Expand glob pattern
    let inputs = if is_glob_pattern(&args.input) {
        expand_glob(&args.input)?
    } else {
        vec![args.input.clone()]
    };

    // Determine output directory
    let output_dir = match &args.output {
        Some(p) if p.is_dir() => p.clone(),
        Some(p) => {
            // Create directory if it doesn't exist
            std::fs::create_dir_all(p)?;
            p.clone()
        }
        None => std::env::current_dir()?,
    };

    println!("[{APP_NAME}] Batch mode: {} files to process", inputs.len());
    info!(files = inputs.len(), output_dir = %output_dir.display(), "Starting batch processing");

    // Initialize FFmpeg once for all files
    video::init()?;

    let mut success_count = 0;
    let mut error_count = 0;

    for (i, input) in inputs.iter().enumerate() {
        let output = batch_output_path(input, &output_dir);

        println!("\n[{APP_NAME}] [{}/{}] Processing {}", i + 1, inputs.len(), input.display());

        // Skip if output exists and --overwrite not set
        if output.exists() && !args.overwrite {
            warn!(input = %input.display(), output = %output.display(), "Skipping: output exists (use --overwrite)");
            println!("[{APP_NAME}] Skipping: output exists");
            error_count += 1;
            continue;
        }

        match run_single_initialized(args, input, &output) {
            Ok(()) => {
                success_count += 1;
                info!(input = %input.display(), output = %output.display(), "Successfully processed");
            }
            Err(e) => {
                error_count += 1;
                error!(input = %input.display(), error = %e, "Failed to process");
                println!("[{APP_NAME}] Error: {e}");
            }
        }
    }

    println!("\n[{APP_NAME}] Batch complete: {} succeeded, {} failed", success_count, error_count);

    if error_count > 0 && success_count == 0 {
        Err(lockframe::Error::Processing("All files failed to process".into()))
    } else {
        Ok(())
    }
}

/// Run stabilization on a single file (initializes FFmpeg).
fn run_single(args: &Args, input: &Path, output: &Path) -> lockframe::Result<()> {
    // Validate input exists
    if !input.exists() {
        return Err(lockframe::Error::InputNotFound(input.to_path_buf()));
    }

    // Check output doesn't exist (unless --overwrite)
    if output.exists() && !args.overwrite {
        return Err(lockframe::Error::OutputExists(output.to_path_buf()));
    }

    // Dry run mode
    if args.dry_run {
        println!("[{APP_NAME}] Dry run mode - no changes will be made");
        println!("[{APP_NAME}] Input: {}", input.display());
        println!("[{APP_NAME}] Output: {}", output.display());
        println!("[{APP_NAME}] Strength: {}", args.strength);
        println!("[{APP_NAME}] Crop: {}", args.crop);
        println!("[{APP_NAME}] Codec: {}", args.codec);
        println!("[{APP_NAME}] Quality: {}", args.quality);
        return Ok(());
    }

    // Initialize FFmpeg
    video::init()?;

    run_single_initialized(args, input, output)
}

/// Run stabilization on a single file (FFmpeg already initialized).
fn run_single_initialized(args: &Args, input: &Path, output: &Path) -> lockframe::Result<()> {
    // Open input video
    println!("[{APP_NAME}] Reading {}", input.display());
    let mut reader = VideoReader::open(input)?;
    let metadata = reader.metadata().clone();

    info!(
        width = metadata.width,
        height = metadata.height,
        fps = %format!("{:.2}", metadata.fps()),
        duration = %format!("{:.2}s", metadata.duration_secs),
        frames = metadata.frame_count,
        codec = %metadata.codec,
        "Input video"
    );

    println!(
        "[{APP_NAME}] Video: {}x{} @ {:.2} fps, {:.2}s (~{} frames)",
        metadata.width,
        metadata.height,
        metadata.fps(),
        metadata.duration_secs,
        metadata.frame_count
    );

    // Create output video
    let mut writer = VideoWriter::create(output, &metadata, args.codec, args.quality)?;

    // Set up audio passthrough if available
    if metadata.audio_stream_index.is_some() {
        if let Err(e) = writer.setup_audio_passthrough(reader.input()) {
            debug!("Audio passthrough not available: {e}");
        } else {
            info!("Audio passthrough enabled");
        }
    }

    // Configure stabilizer
    let stabilizer_config = StabilizerConfig {
        strength: args.strength,
        ..Default::default()
    };

    let mut stabilizer = Stabilizer::new(stabilizer_config)?;

    // PASS 1: Analyze motion
    println!("[{APP_NAME}] Pass 1/2: Analyzing motion...");

    let total_frames = metadata.frame_count;
    let report_interval = (total_frames / 10).max(1);
    let mut frames: Vec<Frame> = Vec::with_capacity(total_frames as usize);
    let mut frame_count = 0u64;

    while let Some(frame) = reader.read_frame()? {
        stabilizer.analyze_frame(&frame)?;
        frames.push(frame);
        frame_count += 1;

        if frame_count % report_interval == 0 || frame_count == total_frames {
            let progress = (frame_count as f64 / total_frames as f64 * 100.0) as u32;
            debug!(frame = frame_count, "Analysis progress: {}%", progress);
            print!("\r[{APP_NAME}] Analyzing: {}% ({}/{})", progress, frame_count, total_frames);
        }
    }
    println!();

    // Finalize analysis and compute smooth trajectory
    stabilizer.finalize_analysis()?;

    let stats = stabilizer.trajectory().statistics();
    info!(
        frames = stats.frame_count,
        max_dx = format!("{:.1}px", stats.max_translation_x),
        max_dy = format!("{:.1}px", stats.max_translation_y),
        max_rot = format!("{:.3}rad", stats.max_rotation),
        "Motion analysis complete"
    );

    // PASS 2: Apply stabilization and write output
    println!("[{APP_NAME}] Pass 2/2: Stabilizing (strength: {})...", args.strength);
    frame_count = 0;

    for (index, frame) in frames.iter().enumerate() {
        let stabilized = stabilizer.stabilize_frame(frame, index)?;
        writer.write_frame(&stabilized)?;
        frame_count += 1;

        if frame_count % report_interval == 0 || frame_count == total_frames {
            let progress = (frame_count as f64 / total_frames as f64 * 100.0) as u32;
            debug!(frame = frame_count, "Stabilization progress: {}%", progress);
            print!("\r[{APP_NAME}] Stabilizing: {}% ({}/{})", progress, frame_count, total_frames);
        }
    }
    println!();

    // Finalize output
    println!("[{APP_NAME}] Writing {}", output.display());
    writer.finish()?;

    info!(
        frames = frame_count,
        output = %output.display(),
        "Stabilization complete"
    );

    println!("[{APP_NAME}] Done ({} frames processed)", frame_count);

    Ok(())
}
