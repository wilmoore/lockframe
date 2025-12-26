# 002. Two-Pass Stabilization Architecture

Date: 2025-12-25

## Status

Accepted

## Context

Video stabilization can be implemented with different approaches:
1. **Single-pass (causal)**: Process frames sequentially, only using past information
2. **Two-pass (non-causal)**: Analyze entire video first, then apply corrections
3. **Multi-pass**: Multiple analysis and refinement passes

The choice affects stabilization quality, latency, and memory usage.

## Decision

Implement a two-pass architecture:

**Pass 1 - Analysis:**
- Read all frames into memory
- Estimate inter-frame motion using block matching
- Build cumulative motion trajectory
- Apply Gaussian smoothing to trajectory (radius: 30 frames)

**Pass 2 - Stabilization:**
- Compute correction transform per frame (smoothed - actual)
- Apply 2D affine transformation with bilinear interpolation
- Write stabilized frames to output

## Consequences

**Positive:**
- Higher quality stabilization (can look ahead and behind)
- Symmetric Gaussian smoothing eliminates temporal artifacts
- Simple, predictable processing model

**Negative:**
- Must load entire video into memory
- Not suitable for very long videos or real-time streaming
- Higher memory footprint (all frames buffered)

**Neutral:**
- Processing time is 2x single-pass (but quality justifies it)
- Matches professional NLE behavior (DaVinci Resolve, Premiere)

## Alternatives Considered

1. **Single-pass with delay buffer** - Lower quality, temporal asymmetry
2. **Streaming two-pass** - More complex, requires temp file or seeking
3. **Neural network approach** - Overkill for MVP, higher compute requirements

## Related

- Planning: `.plan/.done/initial-setup/IMPLEMENTATION_PLAN.md`
- Implementation: `src/main.rs` (processing loop)
- Smoothing: `src/stabilizer/trajectory.rs`
