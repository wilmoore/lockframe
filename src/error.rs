//! Error types for Lockframe.
//!
//! Provides structured error handling with clear categories for
//! different failure modes, enabling proper exit codes and user messaging.

use std::path::PathBuf;

/// Exit codes for the CLI.
///
/// These codes enable automation tools to understand failure modes
/// without parsing error messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ExitCode {
    /// Successful execution
    Success = 0,
    /// General/unknown error
    GeneralError = 1,
    /// Invalid input (file not found, unsupported format)
    InputError = 2,
    /// Processing error (stabilization failed)
    ProcessingError = 3,
    /// Output error (cannot write, disk full)
    OutputError = 4,
}

impl From<ExitCode> for i32 {
    fn from(code: ExitCode) -> Self {
        code as i32
    }
}

impl From<&Error> for ExitCode {
    fn from(error: &Error) -> Self {
        match error {
            Error::InputNotFound(_) | Error::InvalidInput(_) | Error::UnsupportedFormat(_) => {
                ExitCode::InputError
            }
            Error::Processing(_) | Error::MotionEstimation(_) => ExitCode::ProcessingError,
            Error::OutputWrite(_) | Error::OutputExists(_) => ExitCode::OutputError,
            Error::Io(_) | Error::Other(_) => ExitCode::GeneralError,
        }
    }
}

/// Lockframe error types.
///
/// Each variant maps to a specific error category and exit code,
/// enabling structured error handling for automation.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Input file not found
    #[error("Input: File not found: {0}")]
    InputNotFound(PathBuf),

    /// Invalid input file
    #[error("Input: Invalid file: {0}")]
    InvalidInput(String),

    /// Unsupported format/codec
    #[error("Codec: Unsupported format: {0}")]
    UnsupportedFormat(String),

    /// Processing/stabilization error
    #[error("Processing: {0}")]
    Processing(String),

    /// Motion estimation failed
    #[error("Processing: Motion estimation failed: {0}")]
    MotionEstimation(String),

    /// Cannot write output
    #[error("Output: Cannot write: {0}")]
    OutputWrite(String),

    /// Output file already exists
    #[error("Output: File exists (use --overwrite): {0}")]
    OutputExists(PathBuf),

    /// IO error
    #[error("IO: {0}")]
    Io(#[from] std::io::Error),

    /// Other errors
    #[error("{0}")]
    Other(String),
}

/// Result type alias for Lockframe operations.
pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_code_from_error() {
        let input_err = Error::InputNotFound(PathBuf::from("test.mp4"));
        assert_eq!(ExitCode::from(&input_err), ExitCode::InputError);

        let process_err = Error::Processing("test".into());
        assert_eq!(ExitCode::from(&process_err), ExitCode::ProcessingError);

        let output_err = Error::OutputWrite("test".into());
        assert_eq!(ExitCode::from(&output_err), ExitCode::OutputError);
    }

    #[test]
    fn exit_code_values() {
        assert_eq!(ExitCode::Success as u8, 0);
        assert_eq!(ExitCode::GeneralError as u8, 1);
        assert_eq!(ExitCode::InputError as u8, 2);
        assert_eq!(ExitCode::ProcessingError as u8, 3);
        assert_eq!(ExitCode::OutputError as u8, 4);
    }
}
