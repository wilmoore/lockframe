# Architecture Decision Records

This directory contains Architecture Decision Records (ADRs) documenting significant technical decisions.

## What is an ADR?

An ADR captures the context, decision, and consequences of an architecturally significant choice.

## Format

We use the [Michael Nygard format](https://cognitect.com/blog/2011/11/15/documenting-architecture-decisions).

## Naming Convention

- Filename: `NNN-kebab-case-title.md` (e.g., `001-use-pure-rust-motion-estimation.md`)
- NNN = zero-padded sequence number (001, 002, 003...)
- Title in heading must match: `# NNN. Title`

## Index

- [001. Use Pure Rust Block-Matching for Motion Estimation](001-use-pure-rust-motion-estimation.md)
- [002. Two-Pass Stabilization Architecture](002-two-pass-stabilization-architecture.md)
- [003. FFmpeg via ffmpeg-next for Video I/O](003-ffmpeg-via-ffmpeg-next.md)
