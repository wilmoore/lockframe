//! Video reader using FFmpeg.
//!
//! Provides frame-by-frame video decoding with metadata extraction.

use std::path::{Path, PathBuf};

use ffmpeg_next::codec::context::Context as CodecContext;
use ffmpeg_next::decoder::Video as VideoDecoder;
use ffmpeg_next::format::context::Input;
use ffmpeg_next::frame::Video as FfmpegFrame;
use ffmpeg_next::media::Type;
use ffmpeg_next::Packet;

use super::{Frame, VideoMetadata};
use crate::error::{Error, Result};

/// Video file reader.
///
/// Decodes video frames sequentially, providing them as `Frame` objects
/// for processing. Also provides access to audio packets for passthrough.
pub struct VideoReader {
    /// Path to the input file
    path: PathBuf,
    /// FFmpeg input context
    input: Input,
    /// Video decoder
    decoder: VideoDecoder,
    /// Video metadata
    metadata: VideoMetadata,
    /// Current frame index
    frame_index: u64,
    /// Reusable decoded frame buffer
    decoded_frame: FfmpegFrame,
}

impl VideoReader {
    /// Open a video file for reading.
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref();

        // Verify file exists
        if !path.exists() {
            return Err(Error::InputNotFound(path.to_path_buf()));
        }

        // Open input
        let input = ffmpeg_next::format::input(path).map_err(|e| {
            Error::InvalidInput(format!("Cannot open '{}': {}", path.display(), e))
        })?;

        // Extract metadata
        let metadata = VideoMetadata::from_input(&input, path)?;

        // Get video stream
        let video_stream = input
            .streams()
            .best(Type::Video)
            .ok_or_else(|| Error::InvalidInput("No video stream found".into()))?;

        // Create decoder
        let decoder = CodecContext::from_parameters(video_stream.parameters())
            .map_err(|e| Error::InvalidInput(format!("Cannot create decoder context: {e}")))?
            .decoder()
            .video()
            .map_err(|e| Error::InvalidInput(format!("Cannot create video decoder: {e}")))?;

        Ok(Self {
            path: path.to_path_buf(),
            input,
            decoder,
            metadata,
            frame_index: 0,
            decoded_frame: FfmpegFrame::empty(),
        })
    }

    /// Get the video metadata.
    pub fn metadata(&self) -> &VideoMetadata {
        &self.metadata
    }

    /// Get the input file path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Get the current frame index.
    pub fn frame_index(&self) -> u64 {
        self.frame_index
    }

    /// Get the video stream index.
    pub fn video_stream_index(&self) -> usize {
        self.metadata.video_stream_index
    }

    /// Get the audio stream index (if present).
    pub fn audio_stream_index(&self) -> Option<usize> {
        self.metadata.audio_stream_index
    }

    /// Get a reference to the input context for audio passthrough.
    pub fn input(&self) -> &Input {
        &self.input
    }

    /// Get a mutable reference to the input context.
    pub fn input_mut(&mut self) -> &mut Input {
        &mut self.input
    }

    /// Read the next video frame.
    ///
    /// Returns `None` when the video stream is exhausted.
    /// Audio packets are skipped - use `read_packet` for audio passthrough.
    pub fn read_frame(&mut self) -> Result<Option<Frame>> {
        loop {
            // Try to receive a decoded frame first
            match self.decoder.receive_frame(&mut self.decoded_frame) {
                Ok(()) => {
                    let frame = Frame::from_ffmpeg(&self.decoded_frame, self.frame_index)?;
                    self.frame_index += 1;
                    return Ok(Some(frame));
                }
                Err(ffmpeg_next::Error::Other { errno }) if errno == ffmpeg_next::error::EAGAIN => {
                    // Need more packets
                }
                Err(ffmpeg_next::Error::Eof) => {
                    return Ok(None);
                }
                Err(e) => {
                    return Err(Error::Processing(format!("Decode error: {e}")));
                }
            }

            // Read next packet
            match self.read_video_packet()? {
                Some(packet) => {
                    self.decoder.send_packet(&packet).map_err(|e| {
                        Error::Processing(format!("Cannot send packet to decoder: {e}"))
                    })?;
                }
                None => {
                    // End of stream, flush decoder
                    self.decoder.send_eof().ok();
                }
            }
        }
    }

    /// Read the next video packet (skipping non-video packets).
    fn read_video_packet(&mut self) -> Result<Option<Packet>> {
        let video_idx = self.metadata.video_stream_index;

        for (stream, packet) in self.input.packets() {
            if stream.index() == video_idx {
                return Ok(Some(packet));
            }
            // Skip non-video packets (audio, subtitles, etc.)
        }

        Ok(None)
    }

    /// Iterate over all frames in the video.
    pub fn frames(self) -> FrameIterator {
        FrameIterator { reader: self }
    }
}

/// Iterator over video frames.
pub struct FrameIterator {
    reader: VideoReader,
}

impl Iterator for FrameIterator {
    type Item = Result<Frame>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.reader.read_frame() {
            Ok(Some(frame)) => Some(Ok(frame)),
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}

impl std::fmt::Debug for VideoReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VideoReader")
            .field("path", &self.path)
            .field("metadata", &self.metadata)
            .field("frame_index", &self.frame_index)
            .finish()
    }
}
