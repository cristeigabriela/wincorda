//! Single null-terminated string type.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::num::NonZeroUsize;

use crate::error::{ComputeLengthError, NullTerminatedError};
use crate::{CHAR, ComputableLength, Stringable};

/// "Null terminated" is a string type of stringable characters.
///
/// It is only constructable from stringable types, and from inputs
/// that are null terminated, either through the use of the [`TryFrom`] trait
/// or the [`From`] trait.
///
/// Uses copy-on-write semantics to avoid allocation when borrowing from existing data.
#[repr(transparent)]
#[derive(Debug, Clone)]
pub struct NullTerminated<'a, T: Stringable + Clone>(pub(crate) Cow<'a, [T]>);

impl<T: Stringable + Clone> NullTerminated<'_, T> {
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
    pub fn len(&self) -> usize
    where
        T: Default + PartialEq,
    {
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
    pub fn is_empty(&self) -> bool
    where
        T: Default + PartialEq,
    {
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
    pub fn as_bytes(&self) -> &[T]
    where
        T: PartialEq + Default,
    {
        &self.0[0..self.len()]
    }

    /// Returns underlying data as a `&[T]` slice (including the null terminator).
    ///
    /// See also [`as_bytes`](Self::as_bytes) for the slice without the null terminator.
    #[must_use]
    pub fn as_bytes_with_nul(&self) -> &[T] {
        &self.0
    }

    /// Shrinks the buffer to the first null terminator found.
    ///
    /// This should be called after a Windows API has written data into the buffer
    /// to adjust the length to the actual string content.
    ///
    /// If the buffer is currently borrowed, this will clone the data to make it owned.
    /// If no null terminator is found, the buffer is left unchanged.
    pub fn shrink_to_null(&mut self)
    where
        T: PartialEq + Default,
    {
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

impl<T: Stringable + Clone + Default> NullTerminated<'static, T> {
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
impl<T: Stringable + Clone + PartialEq> PartialEq<&[T]> for NullTerminated<'_, T> {
    fn eq(&self, other: &&[T]) -> bool {
        self.0.as_ref() == *other
    }
}

/// Implement comparison between [`NullTerminated`] and `&[T; N]`.
impl<T: Stringable + Clone + PartialEq, const N: usize> PartialEq<&[T; N]>
    for NullTerminated<'_, T>
{
    fn eq(&self, other: &&[T; N]) -> bool {
        self.0.as_ref() == *other
    }
}

/// Implement comparision between [`NullTerminated`] and [`&str`](str)
impl<T: Stringable + Clone + PartialEq + Default> PartialEq<&str> for NullTerminated<'_, T> {
    fn eq(&self, other: &&str) -> bool {
        if self.0.len() == 1 && other.is_empty() {
            return true;
        }

        if self.0.len() - 1 != other.len() {
            return false;
        }

        let bytes = other.as_bytes();
        self.0
            .as_ref()
            .iter()
            .take_while(|&x| *x != T::default())
            .enumerate()
            .all(|(idx, s)| T::from_char(bytes[idx] as char) == *s)
    }
}

/// Implement comparision between [`NullTerminated`] and [`String`].
impl<T: Stringable + Clone + PartialEq + Default> PartialEq<String> for NullTerminated<'_, T> {
    fn eq(&self, other: &String) -> bool {
        if self.0.len() == 1 && other.is_empty() {
            return true;
        }

        if self.0.len() - 1 != other.len() {
            return false;
        }

        let mut chars = other.chars();
        self.0
            .as_ref()
            .iter()
            .take_while(|&x| *x != T::default())
            .all(|s| {
                // Safety: length check above guarantees chars has enough elements
                T::from_char(unsafe { chars.next().unwrap_unchecked() }) == *s
            })
    }
}

/// Implement comparison between [`NullTerminated`] structures.
impl<T: Stringable + Clone + PartialEq> PartialEq for NullTerminated<'_, T> {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_ref() == other.0.as_ref()
    }
}

impl<T: Stringable + Clone + Eq> Eq for NullTerminated<'_, T> {}

/// Hash the underlying buffer contents.
impl<T: Stringable + Clone + Hash> Hash for NullTerminated<'_, T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.as_ref().hash(state);
    }
}

/// Lexicographic ordering of the underlying buffer.
impl<T: Stringable + Clone + PartialOrd> PartialOrd for NullTerminated<'_, T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.0.as_ref().partial_cmp(other.0.as_ref())
    }
}

/// Lexicographic ordering of the underlying buffer.
impl<T: Stringable + Clone + Ord> Ord for NullTerminated<'_, T> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.as_ref().cmp(other.0.as_ref())
    }
}

/// Symmetric comparison: `&str` == [`NullTerminated`].
impl<'a, T: Stringable + Clone + PartialEq + Default> PartialEq<NullTerminated<'a, T>> for &str {
    fn eq(&self, other: &NullTerminated<'a, T>) -> bool {
        other == self
    }
}

/// Symmetric comparison: [`String`] == [`NullTerminated`].
impl<'a, T: Stringable + Clone + PartialEq + Default> PartialEq<NullTerminated<'a, T>> for String {
    fn eq(&self, other: &NullTerminated<'a, T>) -> bool {
        other == self
    }
}

/// Display the string content (excluding the null terminator).
impl<T: Stringable + Clone + Copy + Into<u32> + Default + PartialEq> fmt::Display
    for NullTerminated<'_, T>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for &c in self.0.iter().take_while(|&&c| c != T::default()) {
            if let Some(ch) = char::from_u32(c.into()) {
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
impl<T: Stringable + Clone + PartialEq + Default> TryFrom<*const T> for NullTerminated<'_, T> {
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
impl<T: Stringable + Clone + PartialEq + Default> TryFrom<*mut T> for NullTerminated<'_, T> {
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

/// Create from a borrowed slice (zero allocation).
impl<'a, T: Stringable + PartialEq + Default + Clone> TryFrom<&'a [T]> for NullTerminated<'a, T> {
    type Error = NullTerminatedError;

    fn try_from(value: &'a [T]) -> Result<Self, Self::Error> {
        if !value.ends_with(&[T::default()]) {
            return Err(NullTerminatedError::NoNullTerminator);
        }

        Ok(NullTerminated(Cow::Borrowed(value)))
    }
}

/// Create from an owned Vec.
impl<T: Stringable + PartialEq + Default + Clone> TryFrom<Vec<T>> for NullTerminated<'static, T> {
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
impl<'a, T: Stringable + Clone + Copy + Into<u32> + Default + PartialEq> From<NullTerminated<'a, T>>
    for String
{
    fn from(value: NullTerminated<'a, T>) -> Self {
        value
            .0
            .iter()
            .take_while(|&&c| c != T::default()) // Stop at null terminator
            .filter_map(|&c| std::char::from_u32(c.into()))
            .collect()
    }
}

/// Convert a [`String`] into [`NullTerminated`].
impl<T: Stringable + Clone + Default> From<String> for NullTerminated<'static, T> {
    fn from(value: String) -> Self {
        NullTerminated(Cow::Owned(
            value
                .chars()
                .map(T::from_char)
                .chain(Some(T::default()))
                .collect(),
        ))
    }
}

/// Implement [`AsRef<str>`](AsRef) for [`NullTerminated<CHAR>`](NullTerminated).
impl AsRef<str> for NullTerminated<'_, CHAR> {
    fn as_ref(&self) -> &str {
        unsafe { str::from_utf8_unchecked(self.as_bytes()) }
    }
}
