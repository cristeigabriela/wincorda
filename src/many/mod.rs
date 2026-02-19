//! Double-null terminated multi-string buffer type.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

use std::mem::size_of;

use crate::error::MultiBufferError;
use crate::single::NullTerminated;
use crate::{Stringable, safe_readable_bytes};

/// A double-null terminated buffer containing multiple strings that are delimited
/// by a singular null terminator.
///
/// This is commonly used in Windows for environment blocks, registry multi-string
/// values (`REG_MULTI_SZ`), UI libraries, and other cases where multiple strings are
/// packed into a single buffer.
///
/// Uses copy-on-write semantics to avoid allocation when borrowing from existing data.
#[derive(Debug, Clone)]
pub struct MultiBuffer<'a, T: Stringable>(Cow<'a, [T]>);

impl<T: Stringable> MultiBuffer<'_, T> {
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
    pub fn into_owned(self) -> MultiBuffer<'static, T> {
        MultiBuffer(Cow::Owned(self.0.into_owned()))
    }

    /// Returns the underlying slice.
    #[must_use]
    pub fn as_slice(&self) -> &[T] {
        &self.0
    }

    /// Returns a pointer to the underlying data for FFI.
    #[must_use]
    pub fn as_ptr(&self) -> *const T {
        self.0.as_ptr()
    }

    /// Returns the allocated capacity of the underlying buffer.
    ///
    /// - For **owned** buffers: returns the Vec's actual capacity
    /// - For **borrowed** buffers: returns the same as the slice length
    ///
    /// This is useful when pre-allocating buffers or checking memory usage.
    #[must_use]
    pub const fn capacity(&self) -> usize {
        match &self.0 {
            Cow::Borrowed(slice) => slice.len(),
            Cow::Owned(vec) => vec.capacity(),
        }
    }
}

impl<T: Stringable> MultiBuffer<'_, T> {
    /// Returns an iterator over the contained null-terminated strings.
    #[must_use]
    pub fn iter(&self) -> MultiBufferIter<'_, T> {
        MultiBufferIter { remaining: &self.0 }
    }

    /// Returns an iterator that yields each string as a [`String`].
    ///
    /// This is a convenience method equivalent to `.iter().map(String::from)`.
    pub fn strings(&self) -> impl Iterator<Item = String> + '_ {
        self.iter().map(String::from)
    }

    /// Collects all strings into a Vec.
    #[must_use]
    pub fn to_vec(&self) -> Vec<NullTerminated<'_, T>> {
        self.iter().collect()
    }

    /// Returns the number of strings in the multi-buffer.
    #[must_use]
    pub fn count(&self) -> usize {
        self.iter().count()
    }

    /// Returns `true` if the multi-buffer contains no strings.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        // Empty multi-buffer is just "\0\0", so first element is null
        self.0.first() == Some(&T::default())
    }
}

/// Display the contained strings separated by `, `.
impl<T: Stringable> fmt::Display for MultiBuffer<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for nt in self.iter() {
            if !first {
                write!(f, ", ")?;
            }
            first = false;
            write!(f, "{nt}")?;
        }
        Ok(())
    }
}

impl<'a, T: Stringable> IntoIterator for &'a MultiBuffer<'a, T> {
    type Item = NullTerminated<'a, T>;
    type IntoIter = MultiBufferIter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Consuming iterator for owned [`MultiBuffer`].
impl<T: Stringable> IntoIterator for MultiBuffer<'_, T> {
    type Item = String;
    type IntoIter = MultiBufferIntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        MultiBufferIntoIter {
            data: self.0.into_owned(),
            pos: 0,
        }
    }
}

/// Owning iterator over strings in a [`MultiBuffer`].
pub struct MultiBufferIntoIter<T> {
    data: Vec<T>,
    pos: usize,
}

impl<T: Stringable> Iterator for MultiBufferIntoIter<T> {
    type Item = String;

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos >= self.data.len() {
            return None;
        }

        // Find the next null terminator
        let start = self.pos;
        let len = self.data[start..].iter().position(|x| *x == T::default())?;

        // Empty string (null at start) means end of multi-buffer
        if len == 0 {
            self.pos = self.data.len();
            return None;
        }

        // Move past this string and its null terminator
        self.pos = start + len + 1;

        // Convert to String
        Some(
            self.data[start..start + len]
                .iter()
                .filter_map(|&c| char::from_u32(c.to_u32()))
                .collect(),
        )
    }
}

impl<T: Stringable> std::iter::FusedIterator for MultiBufferIntoIter<T> {}

/// Iterator over strings in a [`MultiBuffer`].
pub struct MultiBufferIter<'a, T> {
    remaining: &'a [T],
}

impl<'a, T: Stringable> Iterator for MultiBufferIter<'a, T> {
    type Item = NullTerminated<'a, T>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining.is_empty() {
            return None;
        }

        // Find the next null terminator
        let len = self.remaining.iter().position(|x| *x == T::default())?;

        // Empty string (null at start) means end of multi-buffer
        if len == 0 {
            self.remaining = &[];
            return None;
        }

        // Include the null terminator in the slice
        let (current, rest) = self.remaining.split_at(len + 1);
        self.remaining = rest;

        // Safety: current ends with null terminator, so try_from will succeed
        Some(NullTerminated::try_from(current).unwrap())
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.remaining.is_empty() || self.remaining[0] == T::default() {
            // Empty or at terminator
            (0, Some(0))
        } else {
            // At least 1 string remaining.
            // Upper bound: each string needs at least 2 elements (1 char + null).
            // The final null terminator takes 1 element, so max strings = (len - 1) / 2.
            let max_strings = self.remaining.len().saturating_sub(1) / 2;
            (1, Some(max_strings.max(1)))
        }
    }
}

impl<T: Stringable> std::iter::FusedIterator for MultiBufferIter<'_, T> {}

/// Find the length of a multi-buffer by locating the double-null terminator.
fn find_multi_buffer_length<T: PartialEq + Default>(slice: &[T]) -> Option<usize> {
    slice
        .windows(2)
        .position(|w| w[0] == T::default() && w[1] == T::default())
        .map(|pos| pos + 2)
}

/// Create a [`MultiBuffer`] from a pointer to multi-buffer data.
///
/// This borrows from the pointer and does not allocate.
impl<T: Stringable> TryFrom<*const T> for MultiBuffer<'_, T> {
    type Error = MultiBufferError;

    /// # Safety
    ///
    /// You must ensure that `value` points to valid, readable memory that
    /// remains valid for lifetime `'a` and contains a properly double-null
    /// terminated multi-buffer.
    #[allow(clippy::not_unsafe_ptr_arg_deref)]
    fn try_from(value: *const T) -> Result<Self, Self::Error> {
        if value.is_null() {
            return Err(MultiBufferError::NullOrEmptyInput);
        }

        // Check how many memory pages are readable.
        let readable_bytes =
            safe_readable_bytes(value.cast::<u8>()).ok_or(MultiBufferError::UnreadableMemory)?;

        // Convert bytes to element count
        let max_elements = readable_bytes / size_of::<T>();

        if max_elements == 0 {
            return Err(MultiBufferError::UnreadableMemory);
        }

        // Create null terminator seeking slice from safe readable length.
        let slice = unsafe { std::slice::from_raw_parts(value, max_elements) };

        // Find double null terminator.
        let length =
            find_multi_buffer_length(slice).ok_or(MultiBufferError::NoDoubleNullTerminator)?;

        // Obtain final slice.
        let slice = unsafe { std::slice::from_raw_parts(value, length) };
        Ok(MultiBuffer(Cow::Borrowed(slice)))
    }
}

/// Create a [`MultiBuffer`] from a mutable pointer to multi-buffer data.
///
/// Delegates to the `*const T` impl by casting; borrows from the pointer.
impl<T: Stringable> TryFrom<*mut T> for MultiBuffer<'_, T> {
    type Error = MultiBufferError;

    #[allow(clippy::not_unsafe_ptr_arg_deref)]
    fn try_from(value: *mut T) -> Result<Self, Self::Error> {
        MultiBuffer::try_from(value.cast_const())
    }
}

/// Create [`MultiBuffer`] from a borrowed slice (validates double-null termination).
impl<'a, T: Stringable> TryFrom<&'a [T]> for MultiBuffer<'a, T> {
    type Error = MultiBufferError;

    fn try_from(value: &'a [T]) -> Result<Self, Self::Error> {
        if !value.ends_with(&[T::default(), T::default()]) {
            return Err(MultiBufferError::NoDoubleNullTerminator);
        }
        Ok(MultiBuffer(Cow::Borrowed(value)))
    }
}

/// Create [`MultiBuffer`] from an owned Vec (validates double-null termination).
impl<T: Stringable> TryFrom<Vec<T>> for MultiBuffer<'static, T> {
    type Error = MultiBufferError;

    fn try_from(value: Vec<T>) -> Result<Self, Self::Error> {
        if !value.ends_with(&[T::default(), T::default()]) {
            return Err(MultiBufferError::NoDoubleNullTerminator);
        }
        Ok(MultiBuffer(Cow::Owned(value)))
    }
}

/// Convert a slice of strings into an owned [`MultiBuffer`].
///
/// Empty strings are skipped since the double-null terminated format
/// cannot represent them (an empty string would create an accidental terminator).
impl<T: Stringable> From<&[String]> for MultiBuffer<'static, T> {
    fn from(strings: &[String]) -> Self {
        let mut data: Vec<T> = Vec::new();

        for s in strings {
            if s.is_empty() {
                continue;
            }
            data.extend(s.chars().map(T::from_char));
            data.push(T::default());
        }

        // For empty input, we need both nulls. For non-empty, the last string's
        // null terminator is the first of the double-null, so we only add one more.
        if data.is_empty() {
            data.push(T::default());
        }
        data.push(T::default());

        MultiBuffer(Cow::Owned(data))
    }
}

/// Convert a Vec of strings into an owned [`MultiBuffer`].
impl<T: Stringable> From<Vec<String>> for MultiBuffer<'static, T> {
    fn from(strings: Vec<String>) -> Self {
        MultiBuffer::from(strings.as_slice())
    }
}

/// Convert a slice of string slices into an owned [`MultiBuffer`].
///
/// Empty strings are skipped since the double-null terminated format
/// cannot represent them (an empty string would create an accidental terminator).
impl<T: Stringable> From<&[&str]> for MultiBuffer<'static, T> {
    fn from(strings: &[&str]) -> Self {
        let mut data: Vec<T> = Vec::new();

        for s in strings {
            if s.is_empty() {
                continue;
            }
            data.extend(s.chars().map(T::from_char));
            data.push(T::default());
        }

        // For empty input, we need both nulls. For non-empty, the last string's
        // null terminator is the first of the double-null, so we only add one more.
        if data.is_empty() {
            data.push(T::default());
        }
        data.push(T::default());

        MultiBuffer(Cow::Owned(data))
    }
}

/// Convert a Vec of string slices into an owned [`MultiBuffer`].
impl<T: Stringable> From<Vec<&str>> for MultiBuffer<'static, T> {
    fn from(strings: Vec<&str>) -> Self {
        MultiBuffer::from(strings.as_slice())
    }
}

/// Implement comparison between [`MultiBuffer`] and `&[&str]`.
impl<T: Stringable> PartialEq<&[&str]> for MultiBuffer<'_, T> {
    fn eq(&self, other: &&[&str]) -> bool {
        let mut iter = self.iter();
        for s in *other {
            match iter.next() {
                Some(nt) if nt == *s => continue,
                _ => return false,
            }
        }
        iter.next().is_none()
    }
}

/// Implement comparison between [`MultiBuffer`] and `Vec<&str>`.
impl<T: Stringable> PartialEq<Vec<&str>> for MultiBuffer<'_, T> {
    fn eq(&self, other: &Vec<&str>) -> bool {
        self == &other.as_slice()
    }
}

/// Implement comparison between [`MultiBuffer`] and `&[String]`.
impl<T: Stringable> PartialEq<&[String]> for MultiBuffer<'_, T> {
    fn eq(&self, other: &&[String]) -> bool {
        let mut iter = self.iter();
        for s in *other {
            match iter.next() {
                Some(nt) if nt == *s => continue,
                _ => return false,
            }
        }
        iter.next().is_none()
    }
}

/// Implement comparison between [`MultiBuffer`] and `Vec<String>`.
impl<T: Stringable> PartialEq<Vec<String>> for MultiBuffer<'_, T> {
    fn eq(&self, other: &Vec<String>) -> bool {
        self == &other.as_slice()
    }
}

/// Symmetric comparison: `&[&str]` == [`MultiBuffer`].
impl<'a, T: Stringable> PartialEq<MultiBuffer<'a, T>> for &[&str] {
    fn eq(&self, other: &MultiBuffer<'a, T>) -> bool {
        other == self
    }
}

/// Symmetric comparison: `Vec<&str>` == [`MultiBuffer`].
impl<'a, T: Stringable> PartialEq<MultiBuffer<'a, T>> for Vec<&str> {
    fn eq(&self, other: &MultiBuffer<'a, T>) -> bool {
        other == self
    }
}

/// Symmetric comparison: `&[String]` == [`MultiBuffer`].
impl<'a, T: Stringable> PartialEq<MultiBuffer<'a, T>> for &[String] {
    fn eq(&self, other: &MultiBuffer<'a, T>) -> bool {
        other == self
    }
}

/// Symmetric comparison: `Vec<String>` == [`MultiBuffer`].
impl<'a, T: Stringable> PartialEq<MultiBuffer<'a, T>> for Vec<String> {
    fn eq(&self, other: &MultiBuffer<'a, T>) -> bool {
        other == self
    }
}

/// Implement comparison between [`MultiBuffer`] structures.
impl<T: Stringable> PartialEq for MultiBuffer<'_, T> {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_ref() == other.0.as_ref()
    }
}

impl<T: Stringable + Eq> Eq for MultiBuffer<'_, T> {}

/// Hash the underlying buffer contents.
impl<T: Stringable + Hash> Hash for MultiBuffer<'_, T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.as_ref().hash(state);
    }
}

/// Lexicographic ordering of the underlying buffer.
impl<T: Stringable + PartialOrd> PartialOrd for MultiBuffer<'_, T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.0.as_ref().partial_cmp(other.0.as_ref())
    }
}

/// Lexicographic ordering of the underlying buffer.
impl<T: Stringable + Ord> Ord for MultiBuffer<'_, T> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.as_ref().cmp(other.0.as_ref())
    }
}
