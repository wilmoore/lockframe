//! Video writer using FFmpeg.
//!
//! Provides video encoding with audio passthrough support.

use std::path::{Path, PathBuf};

use ffmpeg_next::codec::context::Context as CodecContext;
use ffmpeg_next::codec::{self, Id as CodecId};
use ffmpeg_next::encoder::Video as VideoEncoder;
use ffmpeg_next::format::context::Output;
use ffmpeg_next::format::Pixel;
use ffmpeg_next::frame::Video as FfmpegFrame;
use ffmpeg_next::software::scaling::{Context as Scaler, Flags as ScalerFlags};
use ffmpeg_next::{Dictionary, Packet, Rational};

use super::{Frame, VideoMetadata};
use crate::cli::{OutputCodec, QualityPreset};
use crate::error::{Error, Result};

/// Video file writer.
///
/// Encodes frames to video with optional audio passthrough.
pub struct VideoWriter {
    /// Path to the output file
    path: PathBuf,
    /// FFmpeg output context
    output: Output,
    /// Video encoder
    encoder: VideoEncoder,
    /// Video stream index in output
    video_stream_index: usize,
    /// Audio stream index in output (if passthrough enabled)
    audio_stream_index: Option<usize>,
    /// Input video time base (for timestamp conversion)
    input_time_base: Rational,
    /// Output video time base
    output_time_base: Rational,
    /// Target pixel format for encoder
    target_format: Pixel,
    /// Scaler for format conversion
    scaler: Scaler,
    /// Current frame count
    frame_count: u64,
    /// Whether header has been written
    header_written: bool,
}

impl VideoWriter {
    /// Create a new video writer.
    ///
    /// # Arguments
    /// * `path` - Output file path
    /// * `metadata` - Source video metadata to preserve
    /// * `codec` - Output codec selection
    /// * `quality` - Encoding quality preset
    pub fn create<P: AsRef<Path>>(
        path: P,
        metadata: &VideoMetadata,
        codec: OutputCodec,
        quality: QualityPreset,
    ) -> Result<Self> {
        let path = path.as_ref();

        // Create output context
        let mut output = ffmpeg_next::format::output(path).map_err(|e| {
            Error::OutputWrite(format!("Cannot create output '{}': {}", path.display(), e))
        })?;

        // Determine codec
        let codec_id = match codec {
            OutputCodec::Copy => CodecId::H264, // Default to H264 for copy mode
            OutputCodec::H264 => CodecId::H264,
            OutputCodec::H265 => CodecId::HEVC,
        };

        // Find encoder
        let encoder_codec = ffmpeg_next::encoder::find(codec_id).ok_or_else(|| {
            Error::UnsupportedFormat(format!("Encoder not found for {:?}", codec_id))
        })?;

        // Check for global header requirement before borrowing output mutably
        let needs_global_header = output.format().flags().contains(ffmpeg_next::format::Flags::GLOBAL_HEADER);

        // Add video stream
        let mut video_stream = output.add_stream(encoder_codec).map_err(|e| {
            Error::OutputWrite(format!("Cannot add video stream: {e}"))
        })?;

        let video_stream_index = video_stream.index();

        // Configure encoder
        let mut encoder = CodecContext::new_with_codec(encoder_codec)
            .encoder()
            .video()
            .map_err(|e| Error::OutputWrite(format!("Cannot create encoder: {e}")))?;

        encoder.set_width(metadata.width);
        encoder.set_height(metadata.height);
        encoder.set_frame_rate(Some(metadata.frame_rate));
        encoder.set_time_base(Rational::new(
            metadata.frame_rate.denominator(),
            metadata.frame_rate.numerator(),
        ));

        // Set pixel format (most encoders prefer YUV420P)
        let target_format = Pixel::YUV420P;
        encoder.set_format(target_format);

        // Set quality options
        let opts = Self::quality_options(quality);

        // Set global header flag if needed
        if needs_global_header {
            encoder.set_flags(codec::Flags::GLOBAL_HEADER);
        }

        // Open encoder
        let encoder = encoder.open_with(opts).map_err(|e| {
            Error::OutputWrite(format!("Cannot open encoder: {e}"))
        })?;

        // Set stream parameters from encoder
        video_stream.set_parameters(&encoder);

        let output_time_base = video_stream.time_base();

        // Create scaler for RGB24 -> target format conversion
        let scaler = Scaler::get(
            Pixel::RGB24,
            metadata.width,
            metadata.height,
            target_format,
            metadata.width,
            metadata.height,
            ScalerFlags::BILINEAR,
        )
        .map_err(|e| Error::Processing(format!("Cannot create output scaler: {e}")))?;

        Ok(Self {
            path: path.to_path_buf(),
            output,
            encoder,
            video_stream_index,
            audio_stream_index: None,
            input_time_base: metadata.time_base,
            output_time_base,
            target_format,
            scaler,
            frame_count: 0,
            header_written: false,
        })
    }

    /// Get quality encoding options for the given preset.
    fn quality_options(quality: QualityPreset) -> Dictionary<'static> {
        let mut opts = Dictionary::new();

        match quality {
            QualityPreset::Fast => {
                opts.set("preset", "ultrafast");
                opts.set("crf", "23");
            }
            QualityPreset::Balanced => {
                opts.set("preset", "medium");
                opts.set("crf", "18");
            }
            QualityPreset::Quality => {
                opts.set("preset", "slow");
                opts.set("crf", "15");
            }
        }

        opts
    }

    /// Set up audio passthrough from the input.
    ///
    /// This copies the audio stream parameters from the input to enable
    /// direct packet copying without re-encoding.
    pub fn setup_audio_passthrough(&mut self, input: &ffmpeg_next::format::context::Input) -> Result<()> {
        // Find audio stream in input
        let audio_stream = input
            .streams()
            .best(ffmpeg_next::media::Type::Audio)
            .ok_or_else(|| Error::Processing("No audio stream in input".into()))?;

        // Get codec parameters
        let params = audio_stream.parameters();
        let codec = ffmpeg_next::decoder::find(params.id()).ok_or_else(|| {
            Error::Processing("Audio codec not supported".into())
        })?;

        // Add audio stream to output
        let mut output_stream = self.output.add_stream(codec).map_err(|e| {
            Error::OutputWrite(format!("Cannot add audio stream: {e}"))
        })?;

        output_stream.set_parameters(params);

        self.audio_stream_index = Some(output_stream.index());

        Ok(())
    }

    /// Write the file header.
    ///
    /// Must be called before writing any frames or packets.
    pub fn write_header(&mut self) -> Result<()> {
        if self.header_written {
            return Ok(());
        }

        self.output.write_header().map_err(|e| {
            Error::OutputWrite(format!("Cannot write header: {e}"))
        })?;

        self.header_written = true;
        Ok(())
    }

    /// Write a video frame.
    ///
    /// The frame will be encoded and written to the output file.
    pub fn write_frame(&mut self, frame: &Frame) -> Result<()> {
        if !self.header_written {
            self.write_header()?;
        }

        // Create RGB source frame
        let mut rgb_frame = FfmpegFrame::new(Pixel::RGB24, frame.width, frame.height);
        rgb_frame.data_mut(0).copy_from_slice(&frame.data);

        // Convert to target format
        let mut yuv_frame = FfmpegFrame::empty();
        self.scaler.run(&rgb_frame, &mut yuv_frame).map_err(|e| {
            Error::Processing(format!("Frame conversion failed: {e}"))
        })?;

        // Set PTS based on frame count for consistent timing
        // This ensures proper frame timing regardless of input PTS
        let pts = self.frame_count as i64;
        yuv_frame.set_pts(Some(pts));

        // Send to encoder
        self.encoder.send_frame(&yuv_frame).map_err(|e| {
            Error::Processing(format!("Cannot send frame to encoder: {e}"))
        })?;

        // Receive and write encoded packets
        self.receive_and_write_packets()?;

        self.frame_count += 1;
        Ok(())
    }

    /// Write an audio packet (passthrough).
    ///
    /// The packet timestamps are rescaled appropriately.
    pub fn write_audio_packet(&mut self, packet: &Packet, input_time_base: Rational) -> Result<()> {
        let audio_idx = self.audio_stream_index.ok_or_else(|| {
            Error::Processing("Audio passthrough not set up".into())
        })?;

        if !self.header_written {
            self.write_header()?;
        }

        let output_time_base = self.output.stream(audio_idx).unwrap().time_base();

        let mut out_packet = packet.clone();
        out_packet.set_stream(audio_idx);
        out_packet.rescale_ts(input_time_base, output_time_base);

        out_packet.write_interleaved(&mut self.output).map_err(|e| {
            Error::OutputWrite(format!("Cannot write audio packet: {e}"))
        })?;

        Ok(())
    }

    /// Receive encoded packets from the encoder and write them.
    fn receive_and_write_packets(&mut self) -> Result<()> {
        let mut packet = Packet::empty();

        while self.encoder.receive_packet(&mut packet).is_ok() {
            packet.set_stream(self.video_stream_index);
            packet.rescale_ts(
                self.encoder.time_base(),
                self.output.stream(self.video_stream_index).unwrap().time_base(),
            );

            packet.write_interleaved(&mut self.output).map_err(|e| {
                Error::OutputWrite(format!("Cannot write video packet: {e}"))
            })?;
        }

        Ok(())
    }

    /// Flush the encoder and finalize the file.
    ///
    /// Must be called after writing all frames.
    pub fn finish(mut self) -> Result<()> {
        if !self.header_written {
            // Nothing was written
            return Ok(());
        }

        // Flush encoder
        self.encoder.send_eof().ok();
        self.receive_and_write_packets()?;

        // Write trailer
        self.output.write_trailer().map_err(|e| {
            Error::OutputWrite(format!("Cannot write trailer: {e}"))
        })?;

        Ok(())
    }

    /// Get the output file path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Get the number of frames written.
    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }
}

impl std::fmt::Debug for VideoWriter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VideoWriter")
            .field("path", &self.path)
            .field("video_stream_index", &self.video_stream_index)
            .field("audio_stream_index", &self.audio_stream_index)
            .field("frame_count", &self.frame_count)
            .finish()
    }
}
