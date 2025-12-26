# Lockframe Implementation Plan

## Overview

Lockframe is a headless video stabilization engine delivering DaVinci Resolve–grade stabilization through a deterministic CLI. This plan covers the MVP implementation.

---

## Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                         CLI Interface                            │
│                    (clap derive macros)                          │
├─────────────────────────────────────────────────────────────────┤
│                      Job Orchestrator                            │
│              (single file / batch processing)                    │
├──────────────────┬──────────────────┬───────────────────────────┤
│   Video Reader   │   Stabilizer     │    Video Writer           │
│   (ffmpeg-next)  │   (opencv-rust)  │    (ffmpeg-next)          │
├──────────────────┴──────────────────┴───────────────────────────┤
│                    Frame Pipeline                                │
│         decode → analyze → transform → encode                    │
└─────────────────────────────────────────────────────────────────┘
```

---

## Technology Stack

| Component | Crate | Justification |
|-----------|-------|---------------|
| CLI | `clap` (derive) | Industry standard, excellent UX |
| Video I/O | `ffmpeg-next` | High-quality FFmpeg bindings, well-maintained |
| Motion Analysis | `opencv` (rust bindings) | Optical flow, feature detection |
| Logging | `tracing` + `tracing-subscriber` | Structured, async-compatible |
| Error Handling | `thiserror` + `anyhow` | Ergonomic error types |
| Parallelism | `rayon` | Data parallelism for batch processing |
| Progress | `indicatif` | Terminal progress bars |

---

## Directory Structure

```
lockframe/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── LICENSE
├── .gitignore
├── .planning/
│   └── IMPLEMENTATION_PLAN.md
├── src/
│   ├── main.rs              # Entry point, CLI setup
│   ├── lib.rs               # Library exports
│   ├── cli/
│   │   ├── mod.rs
│   │   └── args.rs          # Clap argument definitions
│   ├── video/
│   │   ├── mod.rs
│   │   ├── reader.rs        # FFmpeg video decoding
│   │   ├── writer.rs        # FFmpeg video encoding
│   │   └── frame.rs         # Frame abstractions
│   ├── stabilizer/
│   │   ├── mod.rs
│   │   ├── motion.rs        # Motion estimation (optical flow)
│   │   ├── transform.rs     # Perspective/affine transforms
│   │   ├── smooth.rs        # Motion path smoothing
│   │   └── crop.rs          # Auto-crop to avoid black borders
│   ├── pipeline/
│   │   ├── mod.rs
│   │   ├── single.rs        # Single file processing
│   │   └── batch.rs         # Batch/glob processing
│   └── error.rs             # Error types
└── tests/
    ├── integration/
    │   ├── cli_test.rs
    │   ├── single_file_test.rs
    │   └── batch_test.rs
    └── fixtures/
        └── .gitkeep
```

---

## Implementation Phases

### Phase 1: Project Foundation

**Goal:** Establish project structure with working CLI skeleton

**Tasks:**
1. Initialize Cargo project with workspace structure
2. Configure dependencies in Cargo.toml
3. Implement CLI argument parsing with clap derive
4. Add logging infrastructure with tracing
5. Define error types with thiserror

**CLI Interface (Phase 1):**
```bash
# Basic usage
lockframe input.mp4 output.mp4

# With options
lockframe input.mp4 output.mp4 --strength 0.8 --crop auto

# Batch mode
lockframe ./raw/*.mp4 ./stabilized/

# Verbose output
lockframe input.mp4 output.mp4 -v
```

**Deliverables:**
- Compiling project with CLI that parses arguments
- Structured logging to stderr
- Exit codes: 0 (success), 1 (general error), 2 (input error)

---

### Phase 2: Video I/O Pipeline

**Goal:** Read and write video files with audio passthrough

**Tasks:**
1. Implement video reader using ffmpeg-next
   - Decode video stream to frames
   - Extract stream metadata (fps, resolution, codec)
2. Implement video writer using ffmpeg-next
   - Encode frames back to video
   - Preserve original codec or use sensible default (H.264)
   - Passthrough audio stream untouched
3. Create frame abstraction layer
   - Convert between ffmpeg frames and processing format
   - Handle pixel format conversions

**Deliverables:**
- Can read any video FFmpeg supports
- Can write video with audio passthrough
- Metadata preserved in output

---

### Phase 3: Motion Estimation

**Goal:** Analyze inter-frame motion using optical flow

**Algorithm: Sparse Optical Flow (Lucas-Kanade)**

```
For each frame pair (prev, curr):
  1. Detect good features to track (Shi-Tomasi corners)
  2. Calculate optical flow (Lucas-Kanade pyramid)
  3. Estimate affine or perspective transform
  4. Store motion vector
```

**Tasks:**
1. Implement feature detection (goodFeaturesToTrack)
2. Implement optical flow calculation (calcOpticalFlowPyrLK)
3. Estimate transformation matrix (estimateAffinePartial2D or findHomography)
4. Build motion trajectory from cumulative transforms

**Deliverables:**
- Motion vector for each frame pair
- Cumulative trajectory array

---

### Phase 4: Motion Smoothing & Stabilization

**Goal:** Smooth camera motion and apply corrections

**Algorithm: Gaussian Smoothing of Trajectory**

```
1. Build cumulative trajectory from motion vectors
2. Apply Gaussian filter to smooth trajectory
3. Compute difference: correction = smoothed - original
4. Apply inverse correction to each frame
```

**Smoothing Options:**
- **Camera Lock (default):** Remove all motion (strength = 1.0)
- **Smooth Motion:** Reduce shake while preserving intentional movement

**Tasks:**
1. Implement trajectory accumulation
2. Implement Gaussian smoothing filter
3. Compute per-frame correction transforms
4. Apply perspective warp to frames

**Deliverables:**
- Smoothed trajectory
- Per-frame correction matrices

---

### Phase 5: Frame Transformation & Cropping

**Goal:** Apply corrections and handle border artifacts

**Tasks:**
1. Apply perspective/affine warp to each frame
2. Implement auto-crop to remove black borders
   - Calculate maximum stable region
   - Apply zoom to fill frame
3. Maintain output resolution matching input

**Cropping Strategy:**
```
1. Analyze all correction transforms
2. Find maximum displacement in any direction
3. Calculate crop box that remains fully covered
4. Scale cropped region back to original resolution
```

**Deliverables:**
- Stabilized frames without black borders
- Original resolution maintained

---

### Phase 6: Batch Processing

**Goal:** Process multiple files efficiently

**Tasks:**
1. Implement glob pattern matching for input
2. Generate output filenames automatically
3. Process files in parallel using rayon
4. Per-file error handling (continue on failure)
5. Summary report at completion

**Batch Behavior:**
```bash
lockframe ./input/*.mp4 ./output/
# Creates: ./output/video1_stabilized.mp4, ./output/video2_stabilized.mp4, ...
```

**Deliverables:**
- Glob pattern support
- Parallel batch processing
- Per-file success/failure reporting

---

### Phase 7: Determinism & Polish

**Goal:** Ensure reproducible output and production quality

**Tasks:**
1. Fix random seeds in feature detection
2. Ensure floating-point reproducibility
3. Implement progress bars with indicatif
4. Add dry-run mode (--dry-run)
5. Implement --version and --help
6. Comprehensive error messages

**Deliverables:**
- Byte-identical output for identical input
- Professional CLI experience

---

## CLI Specification

```
USAGE:
    lockframe [OPTIONS] <INPUT> [OUTPUT]

ARGS:
    <INPUT>     Input video file or glob pattern
    [OUTPUT]    Output file or directory (default: input_stabilized.ext)

OPTIONS:
    -s, --strength <FLOAT>     Stabilization strength 0.0-1.0 [default: 1.0]
    -c, --crop <MODE>          Crop mode: auto, none [default: auto]
    -f, --format <CODEC>       Output codec: h264, h265, copy [default: copy]
    -q, --quality <PRESET>     Encoding preset: fast, balanced, quality [default: balanced]
        --overwrite            Overwrite existing output files
        --dry-run              Show what would be done without processing
    -v, --verbose              Increase verbosity (-v, -vv, -vvv)
    -h, --help                 Print help information
    -V, --version              Print version information
```

---

## Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | General error |
| 2 | Invalid input (file not found, unsupported format) |
| 3 | Processing error |
| 4 | Output error (cannot write, disk full) |

---

## Error Messages

Errors follow this format:
```
[lockframe][ERROR] <category>: <message>
```

Examples:
```
[lockframe][ERROR] Input: File not found: ./missing.mp4
[lockframe][ERROR] Codec: Unsupported codec: av1
[lockframe][ERROR] Processing: Motion estimation failed at frame 1234
```

---

## Testing Strategy

### Unit Tests
- Motion estimation on synthetic frame pairs
- Transform matrix calculations
- Trajectory smoothing algorithms

### Integration Tests
- End-to-end CLI invocation
- Batch processing
- Error handling for corrupt inputs

### Fixtures
- Short test videos (2-5 seconds)
- Synthetic motion test cases
- Corrupt/malformed files for error testing

---

## Performance Targets

| Metric | Target | Notes |
|--------|--------|-------|
| 1080p processing | < 2x realtime | On modern CPU |
| Memory usage | < 500MB | For 1080p |
| Startup time | < 100ms | Before first frame |

---

## Dependencies (Cargo.toml)

```toml
[package]
name = "lockframe"
version = "0.1.0"
edition = "2021"
description = "Headless video stabilization engine"
license = "MIT"
repository = "https://github.com/user/lockframe"

[dependencies]
clap = { version = "4", features = ["derive", "env"] }
ffmpeg-next = "7"
opencv = { version = "0.93", default-features = false, features = [
    "calib3d",
    "features2d",
    "imgproc",
    "video",
    "videoio"
]}
thiserror = "2"
anyhow = "1"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
rayon = "1"
indicatif = "0.17"
glob = "0.3"
tempfile = "3"

[dev-dependencies]
assert_cmd = "2"
predicates = "3"
```

---

## Risk Mitigation

| Risk | Mitigation |
|------|------------|
| FFmpeg/OpenCV build complexity | Document build prerequisites clearly |
| Cross-platform differences | CI testing on Linux, macOS, Windows |
| Motion estimation quality | Benchmark against DaVinci Resolve |
| Performance regressions | Automated performance tests |

---

## Success Criteria (from PRD)

- [ ] SC-001: Output is visually stable with no jitter on common handheld footage
- [ ] SC-002: One-command usage works with no flags
- [ ] SC-003: Batch processing completes without manual intervention
- [ ] SC-004: CLI exit codes accurately reflect success or failure
- [ ] SC-005: Output matches DaVinci Resolve stabilization quality in side-by-side tests

---

## Next Steps

1. **Approve this plan** - Review and confirm approach
2. **Initialize project** - Create Cargo.toml and directory structure
3. **Implement Phase 1** - CLI skeleton with logging
4. **Iterate through phases** - Incremental delivery with testing

---

*Plan Version: 1.0*
*Created: 2024*
