//! Single null-terminated string type.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::num::NonZeroUsize;

use crate::error::{ComputeLengthError, NullTerminatedError};
use crate::{CHAR, ComputableLength, Stringable, UCHAR};

/// "Null terminated" is a string type of stringable characters.
///
/// It is only constructable from stringable types, and from inputs
/// that are null terminated, either through the use of the [`TryFrom`] trait
/// or the [`From`] trait.
///
/// Uses copy-on-write semantics to avoid allocation when borrowing from existing data.
#[repr(transparent)]
#[derive(Debug, Clone)]
pub struct NullTerminated<'a, T: Stringable>(pub(crate) Cow<'a, [T]>);

impl<T: Stringable> NullTerminated<'_, T> {
    /// Returns `true` if the data is borrowed (zero-allocation).
    #[inline]
    #[must_use]
    pub const fn is_borrowed(&self) -> bool {
        matches!(self.0, Cow::Borrowed(_))
    }

    /// Returns `true` if the data is owned.
    #[inline]
    #[must_use]
    pub const fn is_owned(&self) -> bool {
        matches!(self.0, Cow::Owned(_))
    }

    /// Converts into an owned version, allocating if currently borrowed.
    #[must_use]
    pub fn into_owned(self) -> NullTerminated<'static, T> {
        NullTerminated(Cow::Owned(self.0.into_owned()))
    }

    /// Returns the length of the string (excluding the null terminator).
    ///
    /// This is the number of characters before the first null terminator,
    /// which matches the behavior of `str::len()`.
    ///
    /// See also:
    /// - [`len_with_nul`](Self::len_with_nul) - buffer length including the null terminator
    /// - [`capacity`](Self::capacity) - allocated capacity (owned buffers only)
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.iter().take_while(|&x| *x != T::default()).count()
    }

    /// Returns the length of the underlying buffer (including the null terminator).
    ///
    /// This is the actual buffer size, not the string length.
    /// For owned buffers created with [`zeroed`](Self::zeroed),
    /// use [`capacity`](Self::capacity) to get the allocated size.
    ///
    /// See also:
    /// - [`len`](Self::len) - string length excluding the null terminator
    /// - [`capacity`](Self::capacity) - allocated capacity (owned buffers only)
    #[must_use]
    pub fn len_with_nul(&self) -> usize {
        self.0.len()
    }

    /// Returns the allocated capacity of the underlying buffer.
    ///
    /// - For **owned** buffers: returns the Vec's actual capacity
    /// - For **borrowed** buffers: returns the same as [`len_with_nul`](Self::len_with_nul)
    ///
    /// This is useful when working with buffers created via [`zeroed`](Self::zeroed)
    /// to verify how much space is available for Windows API calls.
    #[must_use]
    pub const fn capacity(&self) -> usize {
        match &self.0 {
            std::borrow::Cow::Borrowed(slice) => slice.len(),
            std::borrow::Cow::Owned(vec) => vec.capacity(),
        }
    }

    /// Returns `true` if there are no characters (excluding the null terminator).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns a const pointer to the underlying buffer for FFI.
    ///
    /// This does not clone or modify the data, regardless of whether
    /// the buffer is borrowed or owned.
    #[must_use]
    pub fn as_ptr(&self) -> *const T {
        self.0.as_ptr()
    }

    /// Returns a mutable pointer to the underlying buffer for FFI.
    ///
    /// This is useful for passing to Windows APIs that write string data into the buffer.
    ///
    /// # ⚠️ WARNING ⚠️
    ///
    /// **If the buffer is currently borrowed, this will clone the data to make it owned.**
    ///
    /// If you need a `*mut T` for an API that won't actually modify the data, use
    /// [`as_ptr`](Self::as_ptr) and cast it instead to avoid unnecessary cloning:
    /// ```rust,ignore
    /// buffer.as_ptr() as *mut T
    /// ```
    ///
    /// # Safety
    ///
    /// The caller must ensure that any data written through this pointer:
    /// - Does not exceed the buffer's length
    /// - Is properly null-terminated within the buffer
    pub fn as_mut_ptr(&mut self) -> *mut T {
        self.0.to_mut().as_mut_ptr()
    }

    /// Returns underlying data as a `&[T]` slice (excluding the null terminator).
    ///
    /// This is the common case - use [`as_bytes_with_nul`](Self::as_bytes_with_nul) if you
    /// need the null terminator included.
    #[must_use]
    pub fn as_bytes(&self) -> &[T] {
        &self.0[0..self.len()]
    }

    /// Returns underlying data as a `&[T]` slice (including the null terminator).
    ///
    /// See also [`as_bytes`](Self::as_bytes) for the slice without the null terminator.
    #[must_use]
    pub fn as_bytes_with_nul(&self) -> &[T] {
        &self.0
    }

    /// Returns the underlying buffer as a mutable slice, including the null
    /// terminator.
    ///
    /// Useful for passing to FFI APIs that fill a caller-provided buffer (e.g.
    /// shell APIs returning paths via `&mut [u16]`).
    ///
    /// # ⚠️ WARNING ⚠️
    ///
    /// **If the buffer is currently borrowed, this will clone the data to make
    /// it owned.** Mirror the behavior of [`as_mut_ptr`](Self::as_mut_ptr).
    ///
    /// After the FFI call writes data, prefer
    /// [`shrink_to_null`](Self::shrink_to_null) to truncate the buffer to the
    /// actual content.
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        self.0.to_mut().as_mut_slice()
    }

    /// Shrinks the buffer to the first null terminator found.
    ///
    /// This should be called after a Windows API has written data into the buffer
    /// to adjust the length to the actual string content.
    ///
    /// If the buffer is currently borrowed, this will clone the data to make it owned.
    /// If no null terminator is found, the buffer is left unchanged.
    pub fn shrink_to_null(&mut self) {
        let pos = self.len();
        self.0.to_mut().truncate(pos + 1);
    }
}

impl NullTerminated<'_, CHAR> {
    /// Returns underlying data as a [`&str`](str).
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.as_ref()
    }
}

impl<T: Stringable> NullTerminated<'static, T> {
    /// Creates a new owned buffer filled with null values (zeroes).
    ///
    /// The size must be at least 1 (enforced by [`NonZeroUsize`]) to hold the null terminator.
    /// The entire buffer is zero-initialized, making it ready to pass to Windows APIs
    /// that write string data.
    ///
    /// Unlike `Vec::with_capacity`, this actually fills the buffer - use [`len_with_nul`](Self::len_with_nul)
    /// to see the full buffer size, or [`capacity`](Self::capacity) for the underlying allocation.
    ///
    /// # Example
    ///
    /// ```rust
    /// use std::num::NonZeroUsize;
    /// use wincorda::prelude::*;
    ///
    /// let mut buffer = NullTerminated::<WCHAR>::zeroed(NonZeroUsize::new(256).unwrap());
    /// // Pass buffer.as_mut_ptr() to a Windows API...
    /// // Then call buffer.shrink_to_null() to truncate to actual content.
    /// ```
    #[must_use]
    pub fn zeroed(size: NonZeroUsize) -> Self {
        NullTerminated(Cow::Owned(vec![T::default(); size.get()]))
    }
}

/// Implement comparison between [`NullTerminated`] and `&[T]`.
impl<T: Stringable> PartialEq<&[T]> for NullTerminated<'_, T> {
    fn eq(&self, other: &&[T]) -> bool {
        self.0.as_ref() == *other
    }
}

/// Implement comparison between [`NullTerminated`] and `&[T; N]`.
impl<T: Stringable, const N: usize> PartialEq<&[T; N]> for NullTerminated<'_, T> {
    fn eq(&self, other: &&[T; N]) -> bool {
        self.0.as_ref() == *other
    }
}

/// Implement comparision between [`NullTerminated`] and [`&str`](str)
impl<T: Stringable> PartialEq<&str> for NullTerminated<'_, T> {
    fn eq(&self, other: &&str) -> bool {
        let self_bytes = self.as_bytes();

        if self_bytes.is_empty() && other.is_empty() {
            return true;
        }

        let mut other_chars = other.chars();
        for &c in self_bytes {
            match other_chars.next() {
                Some(ch) if T::from_char(ch) == c => continue,
                _ => return false,
            }
        }

        other_chars.next().is_none()
    }
}

/// Implement comparision between [`NullTerminated`] and [`String`].
impl<T: Stringable> PartialEq<String> for NullTerminated<'_, T> {
    fn eq(&self, other: &String) -> bool {
        self == &other.as_str()
    }
}

/// Implement comparison between [`NullTerminated`] structures.
impl<T: Stringable> PartialEq for NullTerminated<'_, T> {
    fn eq(&self, other: &Self) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

impl<T: Stringable + Eq> Eq for NullTerminated<'_, T> {}

/// Hash the string content (excluding trailing nulls).
impl<T: Stringable + Hash> Hash for NullTerminated<'_, T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_bytes().hash(state);
    }
}

/// Lexicographic ordering of string content (excluding trailing nulls).
impl<T: Stringable + PartialOrd> PartialOrd for NullTerminated<'_, T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.as_bytes().partial_cmp(other.as_bytes())
    }
}

/// Lexicographic ordering of string content (excluding trailing nulls).
impl<T: Stringable + Ord> Ord for NullTerminated<'_, T> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_bytes().cmp(other.as_bytes())
    }
}

/// Symmetric comparison: `&str` == [`NullTerminated`].
impl<'a, T: Stringable> PartialEq<NullTerminated<'a, T>> for &str {
    fn eq(&self, other: &NullTerminated<'a, T>) -> bool {
        other == self
    }
}

/// Symmetric comparison: [`String`] == [`NullTerminated`].
impl<'a, T: Stringable> PartialEq<NullTerminated<'a, T>> for String {
    fn eq(&self, other: &NullTerminated<'a, T>) -> bool {
        other == self
    }
}

/// Display the string content (excluding the null terminator).
impl<T: Stringable> fmt::Display for NullTerminated<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for &c in self.0.iter().take_while(|&&c| c != T::default()) {
            if let Some(ch) = char::from_u32(c.to_u32()) {
                write!(f, "{ch}")?;
            }
        }
        Ok(())
    }
}

/// Map [`ComputeLengthError`] to [`NullTerminatedError`].
impl From<ComputeLengthError> for NullTerminatedError {
    fn from(err: ComputeLengthError) -> Self {
        match err {
            ComputeLengthError::NullPointer => Self::NullOrEmptyInput,
            ComputeLengthError::UnreadableMemory => Self::UnreadableMemory,
            ComputeLengthError::NoNullTerminator => Self::NoNullTerminator,
        }
    }
}

/// Create a [`NullTerminated`] string from pointer to stringable data.
///
/// This borrows from the pointer and does not allocate.
impl<T: Stringable> TryFrom<*const T> for NullTerminated<'_, T> {
    type Error = NullTerminatedError;

    /// # Safety
    ///
    /// You must ensure that `value` points to valid, readable memory that
    /// remains valid for lifetime `'a`.
    #[allow(clippy::not_unsafe_ptr_arg_deref)]
    fn try_from(value: *const T) -> Result<Self, Self::Error> {
        let length = value.compute_length(T::default())?;

        // Include the null terminator in the slice
        let slice = unsafe { std::slice::from_raw_parts(value, length + 1) };
        Ok(NullTerminated(Cow::Borrowed(slice)))
    }
}

/// Create a [`NullTerminated`] string from pointer to mutable stringable data.
///
/// This copies the contents at the pointer and allocates.
impl<T: Stringable> TryFrom<*mut T> for NullTerminated<'_, T> {
    type Error = NullTerminatedError;

    /// # Safety
    ///
    /// You must ensure that `value` points to valid, readable memory at the
    /// time of creation.
    #[allow(clippy::not_unsafe_ptr_arg_deref)]
    fn try_from(value: *mut T) -> Result<Self, Self::Error> {
        let length = value.compute_length(T::default())?;

        // Include the null terminator in the slice
        let vec = unsafe { std::slice::from_raw_parts(value, length + 1) }.to_vec();
        Ok(NullTerminated(Cow::Owned(vec)))
    }
}

/// Create a [`NullTerminated`] from a borrowed fixed-size array (zero allocation).
///
/// Delegates to the slice impl after coercing `&[T; N]` to `&[T]`.
impl<'a, T: Stringable, const N: usize> TryFrom<&'a [T; N]> for NullTerminated<'a, T> {
    type Error = NullTerminatedError;

    fn try_from(value: &'a [T; N]) -> Result<Self, Self::Error> {
        NullTerminated::try_from(value.as_slice())
    }
}

/// Create a [`NullTerminated`] from a borrowed slice (zero allocation).
impl<'a, T: Stringable> TryFrom<&'a [T]> for NullTerminated<'a, T> {
    type Error = NullTerminatedError;

    fn try_from(value: &'a [T]) -> Result<Self, Self::Error> {
        if !value.ends_with(&[T::default()]) {
            return Err(NullTerminatedError::NoNullTerminator);
        }

        Ok(NullTerminated(Cow::Borrowed(value)))
    }
}

/// Create a [`NullTerminated`] from an owned Vec.
impl<T: Stringable> TryFrom<Vec<T>> for NullTerminated<'static, T> {
    type Error = NullTerminatedError;

    fn try_from(value: Vec<T>) -> Result<Self, Self::Error> {
        if !value.ends_with(&[T::default()]) {
            return Err(NullTerminatedError::NoNullTerminator);
        }

        Ok(NullTerminated(Cow::Owned(value)))
    }
}

/// Obtain [`String`] from [`NullTerminated`].
///
/// The null terminator is excluded from the resulting String.
impl<'a, T: Stringable> From<NullTerminated<'a, T>> for String {
    fn from(value: NullTerminated<'a, T>) -> Self {
        value
            .0
            .iter()
            .take_while(|&&c| c != T::default()) // Stop at null terminator
            .filter_map(|&c| std::char::from_u32(c.to_u32()))
            .collect()
    }
}

/// Convert a [`&str`](str) into [`NullTerminated`].
///
/// Allocates a new buffer; characters are mapped via [`Stringable::from_char`]
/// and a null terminator is appended. For `T = WCHAR`, characters above
/// `U+FFFF` are truncated to their low 16 bits — this is a `chars()`-based
/// cast, not UTF-16 surrogate-pair encoding.
impl<T: Stringable> From<&str> for NullTerminated<'static, T> {
    fn from(value: &str) -> Self {
        NullTerminated(Cow::Owned(
            value
                .chars()
                .map(T::from_char)
                .chain(Some(T::default()))
                .collect(),
        ))
    }
}

/// Convert a [`Cow<'_, str>`](Cow) into [`NullTerminated`].
///
/// Always allocates a new buffer; the `Cow`'s ownership state is not preserved
/// because the contents must be re-encoded into `T` and null-terminated.
/// See [`From<&str>`](#impl-From<%26str>-for-NullTerminated<'static,+T>) for
/// details about character truncation when `T = WCHAR`.
impl<T: Stringable> From<Cow<'_, str>> for NullTerminated<'static, T> {
    fn from(value: Cow<'_, str>) -> Self {
        Self::from(&*value)
    }
}

/// Convert a [`String`] into [`NullTerminated`].
///
/// See [`From<&str>`](#impl-From<%26str>-for-NullTerminated<'static,+T>) for
/// details about character truncation when `T = WCHAR`.
impl<T: Stringable> From<String> for NullTerminated<'static, T> {
    fn from(value: String) -> Self {
        Self::from(value.as_str())
    }
}

/// Create a [`NullTerminated<CHAR>`] from a borrowed fixed-size `u8` array (zero allocation).
///
/// Delegates to the slice impl after coercing `&[UCHAR; N]` to `&[UCHAR]`.
impl<'a, const N: usize> TryFrom<&'a [UCHAR; N]> for NullTerminated<'a, CHAR> {
    type Error = NullTerminatedError;

    fn try_from(value: &'a [UCHAR; N]) -> Result<Self, Self::Error> {
        NullTerminated::try_from(value.as_slice())
    }
}

/// Create a [`NullTerminated<CHAR>`] from a borrowed `u8` slice (zero allocation).
///
/// This lets you use `b"..."` byte string literals directly with the narrow char type.
/// The bytes are reinterpreted in place — no allocation occurs.
impl<'a> TryFrom<&'a [UCHAR]> for NullTerminated<'a, CHAR> {
    type Error = NullTerminatedError;

    fn try_from(value: &'a [UCHAR]) -> Result<Self, Self::Error> {
        if !value.ends_with(&[0]) {
            return Err(NullTerminatedError::NoNullTerminator);
        }
        if value.iter().any(|&b| b > 127) {
            return Err(NullTerminatedError::InvalidCharacter);
        }
        // Safety: UCHAR (u8) and CHAR (i8) have identical size and alignment.
        // All values are ≤ 127 so they are non-negative as i8.
        let slice =
            unsafe { std::slice::from_raw_parts(value.as_ptr() as *const CHAR, value.len()) };
        Ok(NullTerminated(Cow::Borrowed(slice)))
    }
}

/// Create a [`NullTerminated<CHAR>`] from an owned `u8` vec.
///
/// This lets you use `b"...".to_vec()` directly with the narrow char type.
impl TryFrom<Vec<UCHAR>> for NullTerminated<'static, CHAR> {
    type Error = NullTerminatedError;

    fn try_from(value: Vec<UCHAR>) -> Result<Self, Self::Error> {
        if !value.ends_with(&[0]) {
            return Err(NullTerminatedError::NoNullTerminator);
        }
        if value.iter().any(|&b| b > 127) {
            return Err(NullTerminatedError::InvalidCharacter);
        }
        // Safety: Vec<u8> and Vec<i8> have identical layout.
        // All values are ≤ 127 so they are non-negative as i8.
        let vec = unsafe {
            let mut v = std::mem::ManuallyDrop::new(value);
            Vec::from_raw_parts(v.as_mut_ptr() as *mut CHAR, v.len(), v.capacity())
        };
        Ok(NullTerminated(Cow::Owned(vec)))
    }
}

/// Convert a [`NullTerminated<UCHAR>`] into a [`NullTerminated<CHAR>`].
///
/// Returns [`NullTerminatedError::InvalidCharacter`] if any byte exceeds 127.
impl<'a> TryFrom<NullTerminated<'a, UCHAR>> for NullTerminated<'a, CHAR> {
    type Error = NullTerminatedError;

    fn try_from(value: NullTerminated<'a, UCHAR>) -> Result<Self, Self::Error> {
        if value.0.iter().any(|&b| b > 127) {
            return Err(NullTerminatedError::InvalidCharacter);
        }
        Ok(match value.0 {
            Cow::Borrowed(slice) => {
                // Safety: same layout; all values ≤ 127.
                let reinterpreted = unsafe {
                    std::slice::from_raw_parts(slice.as_ptr() as *const CHAR, slice.len())
                };
                NullTerminated(Cow::Borrowed(reinterpreted))
            }
            Cow::Owned(vec) => {
                // Safety: same layout; all values ≤ 127.
                let converted = unsafe {
                    let mut v = std::mem::ManuallyDrop::new(vec);
                    Vec::from_raw_parts(v.as_mut_ptr() as *mut CHAR, v.len(), v.capacity())
                };
                NullTerminated(Cow::Owned(converted))
            }
        })
    }
}

/// Implement [`AsRef<str>`](AsRef) for [`NullTerminated<CHAR>`](NullTerminated).
impl AsRef<str> for NullTerminated<'_, CHAR> {
    fn as_ref(&self) -> &str {
        unsafe { str::from_utf8_unchecked(std::mem::transmute::<&[CHAR], &[u8]>(self.as_bytes())) }
    }
}
