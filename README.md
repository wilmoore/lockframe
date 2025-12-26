# Lockframe

Headless, CLI-first video stabilization engine delivering DaVinci Resolve-grade stabilization without the GUI overhead.

## Features

- **Zero-config stabilization** - sensible defaults, no flags required for basic use
- **Camera Lock mode** - removes all motion for tripod-like stability (default)
- **Batch processing** - process multiple files with glob patterns
- **Pure Rust implementation** - no OpenCV dependency
- **FFmpeg-powered** - supports any format FFmpeg can decode/encode
- **Two-pass processing** - analyze motion, then apply smooth corrections
- **Audio passthrough** - preserves original audio

## Installation

### Prerequisites

- Rust 1.70+
- FFmpeg 8.0+ (with development libraries)

### Build from source

```bash
git clone https://github.com/yourusername/lockframe.git
cd lockframe
cargo build --release
```

The binary will be at `./target/release/lockframe`.

## Usage

### Basic Usage

```bash
# Stabilize a single video (outputs to input_stabilized.mp4)
lockframe input.mp4

# Specify output path
lockframe input.mp4 output.mp4

# Batch processing with glob pattern
lockframe "raw/*.mp4" stabilized/
```

### Options

```
Usage: lockframe [OPTIONS] <INPUT> [OUTPUT]

Arguments:
  <INPUT>   Input video file or glob pattern
  [OUTPUT]  Output file or directory

Options:
  -s, --strength <STRENGTH>  Stabilization strength 0.0-1.0 [default: 1.0]
                             1.0 = Camera Lock (removes all motion)
                             0.5 = Smooth Motion (reduces shake)
                             0.0 = No stabilization

  -c, --crop <CROP>          Crop mode [default: auto]
                             auto: Crop and zoom to fill frame
                             none: Keep black borders visible

  -f, --format <CODEC>       Output codec [default: copy]
                             copy: Same as input
                             h264: Re-encode with H.264
                             h265: Re-encode with H.265/HEVC

  -q, --quality <QUALITY>    Encoding quality [default: balanced]
                             fast: Quick encoding, larger file
                             balanced: Good quality/speed tradeoff
                             quality: Best quality, slower

      --overwrite            Overwrite existing output files
      --dry-run              Show what would be done without processing
  -v, --verbose              Increase verbosity (-v, -vv, -vvv)
  -h, --help                 Print help
  -V, --version              Print version
```

### Examples

```bash
# Full stabilization (Camera Lock mode)
lockframe shaky-footage.mp4

# Reduce shake while preserving camera movement
lockframe -s 0.5 handheld.mp4 smooth.mp4

# Batch process all MP4s in a folder
lockframe "footage/*.mp4" processed/

# High quality output with H.265
lockframe -f h265 -q quality input.mp4 output.mp4

# Preview what would be processed
lockframe --dry-run "raw/*.mp4" output/
```

## How It Works

Lockframe uses a two-pass stabilization algorithm:

### Pass 1: Motion Analysis
- Converts frames to grayscale
- Uses block matching to track motion between consecutive frames
- Estimates camera motion (translation, rotation, scale) per frame
- Builds a motion trajectory

### Pass 2: Stabilization
- Smooths the trajectory using Gaussian filtering
- Computes correction transforms
- Applies bilinear interpolation for high-quality frame warping
- Writes stabilized output

## Exit Codes

| Code | Meaning |
|------|---------|
| 0    | Success |
| 1    | General error |
| 2    | Input error (file not found, invalid format) |
| 3    | Processing error (stabilization failed) |
| 4    | Output error (write failed) |

## Architecture

```
src/
  cli/         # Command-line argument parsing
  error.rs     # Error types and exit codes
  video/       # FFmpeg-based video I/O
    reader.rs  # Video decoding
    writer.rs  # Video encoding
    frame.rs   # Frame data structure
    metadata.rs # Video metadata
  stabilizer/  # Stabilization engine
    motion.rs  # Block matching motion estimation
    trajectory.rs # Trajectory smoothing
    transform.rs  # 2D affine transforms
```

## Performance

- Processes at ~10-30 fps depending on resolution
- Memory usage scales with frame count (stores all frames for two-pass)
- Uses multi-threaded FFmpeg encoding

## Limitations

- Currently holds all frames in memory (not suitable for very long videos)
- No GPU acceleration yet
- Crop mode always set to auto (none not yet implemented)

## License

MIT
