//! CLI integration tests for Lockframe.

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::TempDir;

/// Get a command for the lockframe binary.
#[allow(deprecated)]
fn lockframe() -> Command {
    Command::cargo_bin("lockframe").unwrap()
}

#[test]
fn test_help_flag() {
    lockframe()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Headless video stabilization engine"))
        .stdout(predicate::str::contains("INPUT"))
        .stdout(predicate::str::contains("--strength"));
}

#[test]
fn test_version_flag() {
    lockframe()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn test_no_args_shows_help() {
    lockframe()
        .assert()
        .failure()
        .stderr(predicate::str::contains("Usage:"));
}

#[test]
fn test_missing_input_file() {
    lockframe()
        .arg("nonexistent_file.mp4")
        .assert()
        .failure()
        .code(2) // InputError exit code
        .stderr(predicate::str::contains("File not found"));
}

#[test]
fn test_dry_run_mode() {
    let temp_dir = TempDir::new().unwrap();
    let input_path = temp_dir.path().join("test_input.mp4");

    // Create a dummy input file
    fs::write(&input_path, b"dummy video content").unwrap();

    lockframe()
        .arg(&input_path)
        .arg("--dry-run")
        .assert()
        .success()
        .stdout(predicate::str::contains("Dry run mode"))
        .stdout(predicate::str::contains("test_input.mp4"));
}

#[test]
fn test_output_exists_without_overwrite() {
    let temp_dir = TempDir::new().unwrap();
    let input_path = temp_dir.path().join("input.mp4");
    let output_path = temp_dir.path().join("output.mp4");

    // Create dummy files
    fs::write(&input_path, b"input").unwrap();
    fs::write(&output_path, b"output").unwrap();

    lockframe()
        .arg(&input_path)
        .arg(&output_path)
        .assert()
        .failure()
        .code(4) // OutputError exit code
        .stderr(predicate::str::contains("File exists"));
}

#[test]
fn test_output_exists_with_overwrite() {
    let temp_dir = TempDir::new().unwrap();
    let input_path = temp_dir.path().join("input.mp4");
    let output_path = temp_dir.path().join("output.mp4");

    // Create dummy files
    fs::write(&input_path, b"input").unwrap();
    fs::write(&output_path, b"output").unwrap();

    // Use --dry-run since we don't have a real video file
    // This tests that --overwrite bypasses the "output exists" check
    lockframe()
        .arg(&input_path)
        .arg(&output_path)
        .arg("--overwrite")
        .arg("--dry-run")
        .assert()
        .success();
}

#[test]
fn test_invalid_strength_too_high() {
    lockframe()
        .args(["test.mp4", "-s", "1.5"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("between 0.0 and 1.0"));
}

#[test]
fn test_invalid_strength_negative() {
    // Use --strength=-0.5 syntax to pass negative value through to our validator
    lockframe()
        .args(["test.mp4", "--strength=-0.5"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("between 0.0 and 1.0"));
}

#[test]
fn test_valid_strength_values() {
    let temp_dir = TempDir::new().unwrap();
    let input_path = temp_dir.path().join("input.mp4");
    fs::write(&input_path, b"input").unwrap();

    // Test valid strength values
    for strength in ["0.0", "0.5", "1.0"] {
        lockframe()
            .arg(&input_path)
            .args(["-s", strength, "--dry-run"])
            .assert()
            .success();
    }
}

#[test]
fn test_verbose_flags() {
    let temp_dir = TempDir::new().unwrap();
    let input_path = temp_dir.path().join("input.mp4");
    fs::write(&input_path, b"input").unwrap();

    // -v should work
    lockframe()
        .arg(&input_path)
        .arg("-v")
        .arg("--dry-run")
        .assert()
        .success();

    // -vvv should work
    lockframe()
        .arg(&input_path)
        .arg("-vvv")
        .arg("--dry-run")
        .assert()
        .success();
}

#[test]
fn test_crop_modes() {
    let temp_dir = TempDir::new().unwrap();
    let input_path = temp_dir.path().join("input.mp4");
    fs::write(&input_path, b"input").unwrap();

    for crop in ["auto", "none"] {
        lockframe()
            .arg(&input_path)
            .args(["--crop", crop, "--dry-run"])
            .assert()
            .success();
    }
}

#[test]
fn test_codec_options() {
    let temp_dir = TempDir::new().unwrap();
    let input_path = temp_dir.path().join("input.mp4");
    fs::write(&input_path, b"input").unwrap();

    for codec in ["copy", "h264", "h265"] {
        lockframe()
            .arg(&input_path)
            .args(["-f", codec, "--dry-run"])
            .assert()
            .success();
    }
}

#[test]
fn test_quality_presets() {
    let temp_dir = TempDir::new().unwrap();
    let input_path = temp_dir.path().join("input.mp4");
    fs::write(&input_path, b"input").unwrap();

    for quality in ["fast", "balanced", "quality"] {
        lockframe()
            .arg(&input_path)
            .args(["-q", quality, "--dry-run"])
            .assert()
            .success();
    }
}

#[test]
fn test_default_output_naming() {
    let temp_dir = TempDir::new().unwrap();
    let input_path = temp_dir.path().join("my_video.mp4");
    fs::write(&input_path, b"input").unwrap();

    lockframe()
        .arg(&input_path)
        .arg("--dry-run")
        .assert()
        .success()
        .stdout(predicate::str::contains("my_video_stabilized.mp4"));
}
