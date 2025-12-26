# 003. FFmpeg via ffmpeg-next for Video I/O

Date: 2025-12-25

## Status

Accepted

## Context

Video stabilization requires reading and writing video files in various formats and codecs. Options for Rust video I/O include:

1. Pure Rust decoders (limited format support)
2. FFmpeg bindings
3. GStreamer bindings
4. External CLI tools

## Decision

Use the `ffmpeg-next` crate (v8.0) for video I/O, which provides safe Rust bindings to the FFmpeg libraries.

Key features utilized:
- Video decoding to RGB24 frames
- H.264/H.265 encoding with quality presets
- Audio stream passthrough (copy without re-encoding)
- Metadata extraction (resolution, fps, duration)

## Consequences

**Positive:**
- Supports virtually any video format FFmpeg handles
- High-quality encoding with mature codecs
- Audio passthrough preserves original audio quality
- Well-maintained crate with active development

**Negative:**
- Requires FFmpeg system libraries (runtime dependency)
- FFmpeg API changes between major versions require crate updates
- Build can be complex on some platforms

**Neutral:**
- ffmpeg-next v8 aligns with system FFmpeg 8.x
- API is idiomatic Rust but mirrors C API concepts

## Alternatives Considered

1. **gstreamer-rs** - More complex pipeline model, heavier dependency
2. **Pure Rust (rav1e, x264-rs)** - Limited codec/format support
3. **CLI wrapper around ffmpeg** - Less control, process overhead
4. **video-rs** - Higher-level but less flexible

## Related

- Planning: `.plan/.done/initial-setup/IMPLEMENTATION_PLAN.md`
- Implementation: `src/video/reader.rs`, `src/video/writer.rs`
