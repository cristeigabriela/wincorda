#![cfg(windows)]
#![doc = include_str!("../README.md")]

pub mod error;
pub mod many;
pub mod prelude;
pub mod single;

use std::mem::{size_of, zeroed};

use winapi::shared::basetsd::SIZE_T;
use winapi::shared::minwindef::LPCVOID;
use winapi::um::memoryapi::VirtualQuery;
use winapi::um::winnt::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
    PAGE_EXECUTE_WRITECOPY, PAGE_READONLY, PAGE_READWRITE, PAGE_WRITECOPY,
};

// Re-export main types at crate root for convenience
pub use error::ComputeLengthError;
pub use many::{MultiBuffer, MultiBufferIntoIter, MultiBufferIter};
pub use single::NullTerminated;

/// Windows CHAR type (8-bit, 7-bit ASCII).
pub type CHAR = i8;

/// Windows UCHAR type (8-bit unsigned).
pub type UCHAR = u8;

/// Windows WCHAR type (16-bit).
pub type WCHAR = u16;

/// Maximum bytes to scan for a null terminator (safety cap even with `VirtualQuery`).
/// Set to 16MB which should cover any reasonable string.
pub(crate) const MAX_SCAN_BYTES: usize = 16 * 1024 * 1024;

/// "Stringable" is a trait that is implemented for types that can
/// be "stringed", eg. [`CHAR`], [`WCHAR`].
///
/// A detail is that, a "stringable" type must also be possible to create
/// from a `char`.
///
/// This helps us implement further traits on the basis that we know
/// a type to be stringable, and thus capable of producing a string.
///
/// The supertraits include all bounds commonly needed for string operations:
/// - `Clone + Copy`: Value semantics for character types
/// - `PartialEq + Default`: Null terminator detection
pub trait Stringable: Clone + Copy + PartialEq + Default {
    fn from_char(c: char) -> Self;
    fn to_u32(self) -> u32;
}

/// Implement Stringable for [`CHAR`]
impl Stringable for CHAR {
    fn from_char(c: char) -> Self {
        c as _
    }

    fn to_u32(self) -> u32 {
        (self as u8) as u32
    }
}

/// Implement Stringable for [`UCHAR`]
impl Stringable for UCHAR {
    fn from_char(c: char) -> Self {
        c as _
    }

    fn to_u32(self) -> u32 {
        self as u32
    }
}

/// Implement Stringable for [`WCHAR`]
impl Stringable for WCHAR {
    fn from_char(c: char) -> Self {
        c as _
    }

    fn to_u32(self) -> u32 {
        self as u32
    }
}

/// Check if a memory protection value indicates readable memory.
#[inline]
const fn is_readable_protection(protect: u32) -> bool {
    matches!(
        protect,
        PAGE_READONLY
            | PAGE_READWRITE
            | PAGE_WRITECOPY
            | PAGE_EXECUTE_READ
            | PAGE_EXECUTE_READWRITE
            | PAGE_EXECUTE_WRITECOPY
    )
}

/// Calculate how many bytes can be safely read starting from `ptr`.
///
/// This walks memory regions using `VirtualQuery` until hitting unreadable
/// memory or the safety cap.
pub(crate) fn safe_readable_bytes(ptr: *const u8) -> Option<usize> {
    let mut total_readable: usize = 0;
    let mut current_addr = ptr as usize;

    loop {
        let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { zeroed() };
        let result = unsafe {
            VirtualQuery(
                current_addr as LPCVOID,
                &raw mut mbi,
                size_of::<MEMORY_BASIC_INFORMATION>() as SIZE_T,
            )
        };

        if result == 0 {
            break;
        }

        // Check if this region is committed and readable
        if mbi.State != MEM_COMMIT || !is_readable_protection(mbi.Protect) {
            break;
        }

        // Calculate how many bytes are readable from current_addr to end of this region
        let region_base = mbi.BaseAddress as usize;
        let region_end = region_base + mbi.RegionSize as usize;
        let bytes_in_region = region_end.saturating_sub(current_addr);

        total_readable = total_readable.saturating_add(bytes_in_region);

        // Safety cap to prevent scanning forever
        if total_readable >= MAX_SCAN_BYTES {
            total_readable = MAX_SCAN_BYTES;
            break;
        }

        // Move to next region
        current_addr = region_end;
    }

    if total_readable > 0 {
        Some(total_readable)
    } else {
        None
    }
}

/// "Computable length" is a trait that is to be implemented for stringy types which
/// have a sentinel character ("described as null value") at the end, denoting the
/// last character of the "string".
///
/// Uses `VirtualQuery` to determine safe memory bounds before scanning.
pub trait ComputableLength {
    type Underlying;

    /// Compute the length of a null-terminated string.
    ///
    /// Returns the number of elements before the null terminator.
    ///
    /// # Errors
    ///
    /// - [`ComputeLengthError::NullPointer`] - The pointer is null.
    /// - [`ComputeLengthError::UnreadableMemory`] - The pointer points to unreadable memory.
    /// - [`ComputeLengthError::NoNullTerminator`] - No null terminator found within readable bounds.
    fn compute_length(&self, null_value: Self::Underlying) -> Result<usize, ComputeLengthError>;
}

/// Compute the length of a Windows const `CHAR*` or `WCHAR*`.
impl<T: Stringable> ComputableLength for *const T {
    type Underlying = T;

    #[inline]
    fn compute_length(&self, null_value: Self::Underlying) -> Result<usize, ComputeLengthError> {
        if self.is_null() {
            return Err(ComputeLengthError::NullPointer);
        }

        // Determine how many bytes we can safely read
        let readable_bytes = safe_readable_bytes((*self).cast::<u8>())
            .ok_or(ComputeLengthError::UnreadableMemory)?;

        // Convert bytes to element count
        let max_elements = readable_bytes / size_of::<T>();

        if max_elements == 0 {
            return Err(ComputeLengthError::UnreadableMemory);
        }

        // Safely search for null terminator within bounds
        let slice = unsafe { std::slice::from_raw_parts(*self, max_elements) };
        slice
            .iter()
            .position(|x| *x == null_value)
            .ok_or(ComputeLengthError::NoNullTerminator)
    }
}

/// Compute the length of a Windows mut `CHAR*` or `WCHAR*`.
impl<T: Stringable> ComputableLength for *mut T {
    type Underlying = T;

    #[inline]
    fn compute_length(&self, null_value: Self::Underlying) -> Result<usize, ComputeLengthError> {
        (*self).cast_const().compute_length(null_value)
    }
}
