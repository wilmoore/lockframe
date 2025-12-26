# 001. Use Pure Rust Block-Matching for Motion Estimation

Date: 2025-12-25

## Status

Accepted

## Context

Video stabilization requires tracking motion between consecutive frames. The initial plan was to use OpenCV's optical flow algorithms (Lucas-Kanade, Farneback) via the `opencv` Rust bindings crate.

During implementation, we encountered persistent build failures with `opencv-rust` due to `libclang` loading issues on macOS (Apple Silicon). Despite attempting multiple solutions:
- Setting `LIBCLANG_PATH` environment variable
- Installing LLVM via Homebrew
- Creating symlinks for libclang.dylib
- Configuring `.cargo/config.toml`

The OpenCV dependency could not be reliably built.

## Decision

Implement motion estimation using a pure Rust block-matching algorithm instead of OpenCV optical flow.

The implementation uses:
- 16x16 pixel blocks
- 32-pixel search radius
- 48-pixel grid spacing
- Sum of Absolute Differences (SAD) for block matching
- RANSAC-like outlier filtering using median motion vectors
- Rotation estimation from motion field divergence

## Consequences

**Positive:**
- Zero external C/C++ dependencies beyond FFmpeg
- Simpler build process across platforms
- Full control over the algorithm
- Easier to debug and optimize

**Negative:**
- May be less accurate than established optical flow algorithms
- No GPU acceleration (OpenCV has CUDA backends)
- More code to maintain

**Neutral:**
- Performance is acceptable for the MVP (~10-30 fps processing)

## Alternatives Considered

1. **OpenCV optical flow** - Rejected due to build issues with libclang on macOS
2. **imageproc/image crates** - Considered but lack motion estimation primitives
3. **External CLI tools (vid.stab)** - Rejected to maintain pure Rust solution
4. **WASM-based solutions** - Overkill for CLI tool

## Related

- Planning: `.plan/.done/initial-setup/IMPLEMENTATION_PLAN.md`
- Implementation: `src/stabilizer/motion.rs`
