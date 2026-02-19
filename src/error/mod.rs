//! Error types for the `wincorda` library.

use thiserror::Error;

/// Error type for [`ComputableLength::compute_length`](crate::ComputableLength::compute_length).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ComputeLengthError {
    /// The pointer was null.
    #[error("Pointer is null")]
    NullPointer,
    /// The pointer points to memory that is not readable.
    #[error("Pointer points to unreadable memory")]
    UnreadableMemory,
    /// No null terminator was found within readable memory bounds.
    #[error("No null terminator found within readable memory bounds")]
    NoNullTerminator,
}

#[derive(PartialEq, Eq, Error, Debug)]
pub enum NullTerminatedError {
    #[error("Tried to create NullTerminated from null or empty input")]
    NullOrEmptyInput,
    #[error("No null terminator found within readable memory bounds")]
    NoNullTerminator,
    #[error("Pointer points to unreadable or invalid memory")]
    UnreadableMemory,
    #[error("Input contains a character outside the valid range for this type")]
    InvalidCharacter,
}

#[derive(PartialEq, Eq, Error, Debug)]
pub enum MultiBufferError {
    #[error("Tried to create MultiBuffer from null or empty input")]
    NullOrEmptyInput,
    #[error("No double-null terminator found within readable memory bounds")]
    NoDoubleNullTerminator,
    #[error("Pointer points to unreadable or invalid memory")]
    UnreadableMemory,
}

#[derive(PartialEq, Eq, Error, Debug)]
pub enum Error {
    #[error("Null terminated error: {0}")]
    NullTerminated(#[from] NullTerminatedError),
    #[error("Multi buffer error: {0}")]
    MultiBuffer(#[from] MultiBufferError),
}

#[allow(unused)]
pub type Result<T> = std::result::Result<T, Error>;
