//! Convenient re-exports for common use.
//!
//! # Usage
//!
//! ```
//! use wincorda::prelude::*;
//! ```

pub use crate::error::{ComputeLengthError, Error, MultiBufferError, NullTerminatedError, Result};
pub use crate::many::{MultiBuffer, MultiBufferIter};
pub use crate::single::NullTerminated;
pub use crate::{CHAR, ComputableLength, Stringable, WCHAR};
