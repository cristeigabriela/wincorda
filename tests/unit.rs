#![cfg(windows)]

#[cfg(test)]
#[allow(clippy::manual_c_str_literals)]
mod tests {
    use wincorda::{
        CHAR, ComputableLength, MultiBuffer, NullTerminated, UCHAR, WCHAR,
        error::{MultiBufferError, NullTerminatedError},
    };

    /// Reinterpret a `&[u8]` byte string literal as `&[CHAR]` (`&[i8]`).
    /// Safe for ASCII-only inputs (values 0–127).
    fn cs(b: &[u8]) -> &[CHAR] {
        unsafe { std::slice::from_raw_parts(b.as_ptr() as *const CHAR, b.len()) }
    }

    #[test]
    fn compute_length_from_ptr() {
        let str_u8_ptr = b"hiii!\0".as_ptr() as *const CHAR;
        assert_eq!(str_u8_ptr.compute_length(0), Ok(5));

        let str_u16: Vec<WCHAR> = b"hiii!\0".iter().copied().map(u16::from).collect();
        let str_u16_ptr = str_u16.as_ptr();
        assert_eq!(str_u16_ptr.compute_length(0), Ok(5));

        // "Привет"
        let str_u16_rus_ptr = b"\x1f\x04@\x048\x042\x045\x04B\x04\0\0"
            .as_ptr()
            .cast::<WCHAR>();
        assert_eq!(str_u16_rus_ptr.compute_length(0), Ok(6));
    }

    #[test]
    fn null_terminated_from_ptr() {
        let str_ptr = b"heeellloooo\0".as_ptr() as *const CHAR;
        let nt = NullTerminated::try_from(str_ptr);
        assert!(nt.is_ok());

        let nt = nt.unwrap();
        assert!(nt.is_borrowed());
        assert_eq!(nt, cs(b"heeellloooo\0"));
        assert_ne!(nt, cs(b"bleeh!\0"));
    }

    #[test]
    fn null_terminated_no_null_term_slice() {
        let wiii: &[CHAR] = cs(b"wiii!");
        let nt = NullTerminated::try_from(wiii);
        assert_eq!(nt, Err(NullTerminatedError::NoNullTerminator));
    }

    #[test]
    fn null_terminated_no_null_term_vec() {
        let vec: Vec<CHAR> = b"wiii!".iter().map(|&b| b as CHAR).collect();
        let nt = NullTerminated::try_from(vec);
        assert_eq!(nt, Err(NullTerminatedError::NoNullTerminator));
    }

    #[test]
    fn null_terminated_into_owned() {
        let str_ptr = b"hello\0".as_ptr() as *const CHAR;
        let borrowed = NullTerminated::try_from(str_ptr).unwrap();
        assert!(borrowed.is_borrowed());

        let owned = borrowed.into_owned();
        assert!(owned.is_owned());
    }

    #[test]
    fn string_from_null_terminated() {
        let nt = NullTerminated::try_from(
            b"\x1f\x04@\x048\x042\x045\x04B\x04\0\0"
                .as_ptr()
                .cast::<WCHAR>(),
        );
        assert!(nt.is_ok());

        let nt = nt.unwrap();
        let string = String::from(nt);
        assert_eq!(string, "Привет".to_string());
    }

    #[test]
    fn null_terminated_from_slice() {
        let slice: &[CHAR] = cs(b"borrowed\0");
        let nt = NullTerminated::try_from(slice).unwrap();
        assert!(nt.is_borrowed()); // No allocation from slice
        assert_eq!(nt, cs(b"borrowed\0"));

        let vec: Vec<CHAR> = b"owned\0".iter().map(|&b| b as CHAR).collect();
        let nt = NullTerminated::try_from(vec).unwrap();
        assert!(nt.is_owned());
        assert_eq!(nt, cs(b"owned\0"));
    }

    #[test]
    fn null_terminated_from_string() {
        let nt: NullTerminated<CHAR> = "hoh".to_string().into();
        assert_eq!(nt, cs(b"hoh\0"));
    }

    #[test]
    fn null_terminated_eq_str() {
        let nt: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"hello\0")).unwrap();

        assert_eq!(nt, "hello");
        assert_ne!(nt, "world");
        assert_ne!(nt, "hell");
        assert_ne!(nt, "hello!");

        // Empty string comparison
        let empty_nt: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"\0")).unwrap();
        assert_eq!(empty_nt, "");
        assert_ne!(empty_nt, "a");
    }

    #[test]
    fn null_terminated_eq_string() {
        let nt: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"world\0")).unwrap();

        assert_eq!(nt, "world".to_string());
        assert_ne!(nt, "hello".to_string());
        assert_ne!(nt, "worl".to_string());
        assert_ne!(nt, "world!".to_string());

        // Empty string comparison
        let empty_nt: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"\0")).unwrap();
        assert_eq!(empty_nt, String::new());
        assert_ne!(empty_nt, "x".to_string());
    }

    #[test]
    fn null_terminated_eq_str_wide() {
        let data: Vec<WCHAR> = vec!['t' as u16, 'e' as u16, 's' as u16, 't' as u16, 0];
        let nt: NullTerminated<WCHAR> = NullTerminated::try_from(data).unwrap();

        assert_eq!(nt, "test");
        assert_ne!(nt, "other");
    }

    #[test]
    fn null_terminated_eq_string_wide() {
        let data: Vec<WCHAR> = vec!['w' as u16, 'i' as u16, 'd' as u16, 'e' as u16, 0];
        let nt: NullTerminated<WCHAR> = NullTerminated::try_from(data).unwrap();

        assert_eq!(nt, "wide".to_string());
        assert_ne!(nt, "narrow".to_string());
    }

    #[test]
    fn multi_buffer_from_ptr() {
        // "hello\0world\0\0" - two strings with double-null terminator
        let data: &[CHAR] = cs(b"hello\0world\0\0");
        let ptr = data.as_ptr();

        let mb = MultiBuffer::try_from(ptr);
        assert!(mb.is_ok());

        let mb = mb.unwrap();
        assert!(mb.is_borrowed());

        let strings: Vec<_> = mb.iter().collect();
        assert_eq!(strings.len(), 2);
        assert_eq!(strings[0], cs(b"hello\0"));
        assert_eq!(strings[1], cs(b"world\0"));
    }

    #[test]
    fn multi_buffer_iter() {
        let data: &[CHAR] = cs(b"one\0two\0three\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();

        let strings: Vec<_> = mb.iter().collect();
        assert_eq!(strings.len(), 3);
        assert_eq!(strings[0], cs(b"one\0"));
        assert_eq!(strings[1], cs(b"two\0"));
        assert_eq!(strings[2], cs(b"three\0"));
    }

    #[test]
    fn multi_buffer_empty() {
        // Just double-null (empty multi-buffer)
        let data: &[CHAR] = cs(b"\0\0");
        let ptr = data.as_ptr();

        let mb = MultiBuffer::try_from(ptr);
        assert!(mb.is_ok());

        let mb = mb.unwrap();
        assert_eq!(mb.iter().count(), 0);
    }

    #[test]
    fn multi_buffer_single_string() {
        let data: &[CHAR] = cs(b"only\0\0");
        let ptr = data.as_ptr();

        let mb = MultiBuffer::try_from(ptr).unwrap();
        let strings: Vec<_> = mb.iter().collect();

        assert_eq!(strings.len(), 1);
        assert_eq!(strings[0], cs(b"only\0"));
    }

    #[test]
    fn multi_buffer_from_string_vec() {
        let strings = vec!["foo".to_string(), "bar".to_string(), "baz".to_string()];
        let mb: MultiBuffer<CHAR> = strings.into();

        assert!(mb.is_owned());

        let result: Vec<_> = mb.iter().collect();
        assert_eq!(result.len(), 3);
        assert_eq!(result[0], cs(b"foo\0"));
        assert_eq!(result[1], cs(b"bar\0"));
        assert_eq!(result[2], cs(b"baz\0"));
    }

    #[test]
    fn multi_buffer_wide_chars() {
        let data: Vec<WCHAR> = vec![
            'h' as u16, 'i' as u16, 0, 'b' as u16, 'y' as u16, 'e' as u16, 0, 0,
        ];
        let ptr = data.as_ptr();

        let mb = MultiBuffer::try_from(ptr).unwrap();
        assert!(mb.is_borrowed());

        let strings: Vec<_> = mb.iter().collect();
        assert_eq!(strings.len(), 2);

        // String::from excludes the null terminator
        let s1 = String::from(strings[0].clone());
        let s2 = String::from(strings[1].clone());
        assert_eq!(s1, "hi");
        assert_eq!(s2, "bye");
    }

    #[test]
    fn multi_buffer_into_owned() {
        let data: &[CHAR] = cs(b"test\0\0");
        let borrowed = MultiBuffer::try_from(data).unwrap();
        assert!(borrowed.is_borrowed());

        let owned = borrowed.into_owned();
        assert!(owned.is_owned());
    }

    #[test]
    fn multi_buffer_to_vec() {
        let data: &[CHAR] = cs(b"a\0b\0c\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();

        let vec = mb.to_vec();
        assert_eq!(vec.len(), 3);
    }

    #[test]
    fn multi_buffer_no_double_null_slice() {
        let data: &[CHAR] = cs(b"missing\0terminator");
        let mb: Result<MultiBuffer<CHAR>, _> = MultiBuffer::try_from(data);
        assert!(mb.is_err());
        assert_eq!(mb.unwrap_err(), MultiBufferError::NoDoubleNullTerminator);
    }

    #[test]
    fn multi_buffer_no_double_null_vec() {
        let data: Vec<CHAR> = b"missing\0terminator".iter().map(|&b| b as CHAR).collect();
        let mb: Result<MultiBuffer<CHAR>, _> = MultiBuffer::try_from(data);
        assert!(mb.is_err());
        assert_eq!(mb.unwrap_err(), MultiBufferError::NoDoubleNullTerminator);
    }

    #[test]
    fn multi_buffer_from_str_slice() {
        let strings: &[&str] = &["alpha", "beta", "gamma"];
        let mb: MultiBuffer<CHAR> = strings.into();

        assert!(mb.is_owned());

        let result: Vec<_> = mb.iter().collect();
        assert_eq!(result.len(), 3);
        assert_eq!(result[0], cs(b"alpha\0"));
        assert_eq!(result[1], cs(b"beta\0"));
        assert_eq!(result[2], cs(b"gamma\0"));
    }

    #[test]
    fn multi_buffer_from_str_vec() {
        let strings: Vec<&str> = vec!["one", "two"];
        let mb: MultiBuffer<CHAR> = strings.into();

        assert!(mb.is_owned());

        let result: Vec<_> = mb.iter().collect();
        assert_eq!(result.len(), 2);
        assert_eq!(result[0], cs(b"one\0"));
        assert_eq!(result[1], cs(b"two\0"));
    }

    #[test]
    fn multi_buffer_eq_str_slice() {
        let data: &[CHAR] = cs(b"hello\0world\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();

        let expected: &[&str] = &["hello", "world"];
        assert_eq!(mb, expected);

        let wrong: &[&str] = &["hello", "wrong"];
        assert_ne!(mb, wrong);

        let too_few: &[&str] = &["hello"];
        assert_ne!(mb, too_few);

        let too_many: &[&str] = &["hello", "world", "extra"];
        assert_ne!(mb, too_many);
    }

    #[test]
    fn multi_buffer_eq_string_slice() {
        let data: &[CHAR] = cs(b"foo\0bar\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();

        let expected: &[String] = &["foo".to_string(), "bar".to_string()];
        assert_eq!(mb, expected);

        let wrong: &[String] = &["foo".to_string(), "baz".to_string()];
        assert_ne!(mb, wrong);
    }

    #[test]
    fn multi_buffer_eq_str_vec() {
        let data: &[CHAR] = cs(b"alpha\0beta\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();

        let expected: Vec<&str> = vec!["alpha", "beta"];
        assert_eq!(mb, expected);

        let wrong: Vec<&str> = vec!["alpha", "gamma"];
        assert_ne!(mb, wrong);
    }

    #[test]
    fn multi_buffer_eq_string_vec() {
        let data: &[CHAR] = cs(b"one\0two\0three\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();

        let expected: Vec<String> = vec!["one".to_string(), "two".to_string(), "three".to_string()];
        assert_eq!(mb, expected);

        let wrong: Vec<String> = vec!["one".to_string(), "two".to_string()];
        assert_ne!(mb, wrong);
    }

    #[test]
    fn multi_buffer_eq_empty() {
        let data: &[CHAR] = cs(b"\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();

        let empty_slice: &[&str] = &[];
        assert_eq!(mb, empty_slice);

        let empty_vec: Vec<String> = vec![];
        assert_eq!(mb, empty_vec);
    }

    #[test]
    fn null_terminated_display() {
        let nt: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"hello\0")).unwrap();
        assert_eq!(format!("{nt}"), "hello");

        let empty: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"\0")).unwrap();
        assert_eq!(format!("{empty}"), "");
    }

    #[test]
    fn null_terminated_display_wide() {
        let data: Vec<WCHAR> = vec!['w' as u16, 'i' as u16, 'd' as u16, 'e' as u16, 0];
        let nt: NullTerminated<WCHAR> = NullTerminated::try_from(data).unwrap();
        assert_eq!(format!("{nt}"), "wide");
    }

    #[test]
    fn multi_buffer_display() {
        let data: &[CHAR] = cs(b"foo\0bar\0baz\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();
        assert_eq!(format!("{mb}"), "foo, bar, baz");

        let single: &[CHAR] = cs(b"only\0\0");
        let mb_single = MultiBuffer::try_from(single).unwrap();
        assert_eq!(format!("{mb_single}"), "only");

        let empty: &[CHAR] = cs(b"\0\0");
        let mb_empty = MultiBuffer::try_from(empty).unwrap();
        assert_eq!(format!("{mb_empty}"), "");
    }

    #[test]
    fn multi_buffer_as_ptr() {
        let data: &[CHAR] = cs(b"a\0b\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();

        // as_ptr for FFI
        assert_eq!(mb.as_ptr(), data.as_ptr());

        // as_slice for accessing raw data
        assert_eq!(mb.as_slice().len(), 5); // "a\0b\0\0"
        assert!(!mb.as_slice().is_empty());

        let empty: &[CHAR] = cs(b"\0\0");
        let mb_empty = MultiBuffer::try_from(empty).unwrap();
        assert_eq!(mb_empty.as_slice().len(), 2);
    }

    #[test]
    fn multi_buffer_count() {
        let data: &[CHAR] = cs(b"a\0b\0c\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();
        assert_eq!(mb.count(), 3);

        let single: &[CHAR] = cs(b"only\0\0");
        let mb_single = MultiBuffer::try_from(single).unwrap();
        assert_eq!(mb_single.count(), 1);

        let empty: &[CHAR] = cs(b"\0\0");
        let mb_empty = MultiBuffer::try_from(empty).unwrap();
        assert_eq!(mb_empty.count(), 0);
    }

    #[test]
    fn multi_buffer_is_empty() {
        let data: &[CHAR] = cs(b"a\0b\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();
        assert!(!mb.is_empty());

        let empty: &[CHAR] = cs(b"\0\0");
        let mb_empty = MultiBuffer::try_from(empty).unwrap();
        assert!(mb_empty.is_empty());
    }

    #[test]
    fn null_terminated_symmetric_eq() {
        let nt: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"hello\0")).unwrap();

        // Both directions work
        assert_eq!(nt, "hello");
        assert_eq!("hello", nt);

        assert_ne!(nt, "world");
        assert_ne!("world", nt);

        // With String
        assert_eq!(nt, "hello".to_string());
        assert_eq!("hello".to_string(), nt);
    }

    #[test]
    fn null_terminated_symmetric_eq_wide() {
        let data: Vec<WCHAR> = vec!['h' as u16, 'i' as u16, 0];
        let nt: NullTerminated<WCHAR> = NullTerminated::try_from(data).unwrap();

        assert_eq!(nt, "hi");
        assert_eq!("hi", nt);
    }

    #[test]
    fn null_terminated_as_ref_str_trait() {
        fn get_str<T: AsRef<str>>(s: &T) -> &str {
            s.as_ref()
        }

        let data: &[CHAR] = cs(b"hello, world\0");
        let nt = NullTerminated::try_from(data).unwrap();
        assert_eq!(get_str(&nt), "hello, world");
    }

    #[test]
    fn multi_buffer_symmetric_eq() {
        let rust_strings = vec!["hello", "world"];
        let mb: MultiBuffer<CHAR> = rust_strings.clone().into();

        // Both directions work, as well
        assert_eq!(mb, rust_strings);
        assert_eq!(rust_strings, mb);
    }

    #[test]
    fn multi_buffer_symmetric_eq_wide() {
        let rust_strings: Vec<String> = vec!["hello".to_string(), "world".to_string()];
        let mb: MultiBuffer<WCHAR> = rust_strings.clone().into();

        assert_eq!(rust_strings, mb);
        assert_eq!(mb, rust_strings);
    }

    // =====================================================
    // Additional NullTerminated tests for full coverage
    // =====================================================

    #[test]
    fn null_terminated_zeroed() {
        use std::num::NonZeroUsize;

        let size = NonZeroUsize::new(256).unwrap();
        let buf: NullTerminated<CHAR> = NullTerminated::zeroed(size);

        // Should be owned (allocated)
        assert!(buf.is_owned());

        // Buffer length equals size (filled with nulls)
        assert_eq!(buf.len_with_nul(), 256);

        // Capacity should be at least what we requested
        assert!(buf.capacity() >= 256);

        // String length should be 0 (all nulls, so no characters before null)
        assert_eq!(buf.len(), 0);

        // is_empty should return true
        assert!(buf.is_empty());
    }

    #[test]
    fn null_terminated_zeroed_wide() {
        use std::num::NonZeroUsize;

        let size = NonZeroUsize::new(128).unwrap();
        let buf: NullTerminated<WCHAR> = NullTerminated::zeroed(size);

        assert!(buf.is_owned());
        assert_eq!(buf.len_with_nul(), 128);
        assert!(buf.capacity() >= 128);
    }

    #[test]
    fn null_terminated_shrink_to_null() {
        use std::num::NonZeroUsize;

        let size = NonZeroUsize::new(100).unwrap();
        let mut buf: NullTerminated<CHAR> = NullTerminated::zeroed(size);

        // Simulate writing "hello" into the buffer (like a Windows API would)
        let data = b"hello";
        unsafe {
            std::ptr::copy_nonoverlapping(
                data.as_ptr() as *const CHAR,
                buf.as_mut_ptr(),
                data.len(),
            );
        }

        // Buffer still has length 100
        assert_eq!(buf.len_with_nul(), 100);

        // But string length should be 5 (characters before null)
        assert_eq!(buf.len(), 5);

        // Shrink to actual content
        buf.shrink_to_null();

        // Now buffer length should be 6 (5 chars + null terminator)
        assert_eq!(buf.len_with_nul(), 6);
        assert_eq!(buf.len(), 5);
        assert_eq!(buf, "hello");
    }

    #[test]
    fn null_terminated_shrink_to_null_wide() {
        use std::num::NonZeroUsize;

        let size = NonZeroUsize::new(50).unwrap();
        let mut buf: NullTerminated<WCHAR> = NullTerminated::zeroed(size);

        // Write "hi" as wide chars
        let ptr = buf.as_mut_ptr();
        unsafe {
            *ptr = 'h' as u16;
            *ptr.add(1) = 'i' as u16;
            // Index 2 is already 0 (null) from zeroed
        }

        assert_eq!(buf.len_with_nul(), 50);
        buf.shrink_to_null();
        assert_eq!(buf.len_with_nul(), 3); // 'h', 'i', '\0'
        assert_eq!(buf.len(), 2);
    }

    #[test]
    fn null_terminated_as_ptr() {
        let data: &[CHAR] = cs(b"test\0");
        let nt = NullTerminated::try_from(data).unwrap();

        // as_ptr should return the same pointer as the slice
        assert_eq!(nt.as_ptr(), data.as_ptr());

        // Should work for owned data too
        let owned: NullTerminated<CHAR> = "owned".to_string().into();
        let ptr = owned.as_ptr();
        assert!(!ptr.is_null());

        // Verify content through pointer
        unsafe {
            assert_eq!(*ptr, b'o' as CHAR);
            assert_eq!(*ptr.add(1), b'w' as CHAR);
        }
    }

    #[test]
    fn null_terminated_as_mut_ptr() {
        // Borrowed data becomes owned when as_mut_ptr is called
        let data: &[CHAR] = cs(b"test\0");
        let mut nt = NullTerminated::try_from(data).unwrap();
        assert!(nt.is_borrowed());

        let _ptr = nt.as_mut_ptr();
        assert!(nt.is_owned()); // Now owned due to to_mut()

        // Already owned data stays owned
        let mut owned: NullTerminated<CHAR> = "hello".to_string().into();
        assert!(owned.is_owned());
        let _ptr = owned.as_mut_ptr();
        assert!(owned.is_owned());
    }

    #[test]
    fn null_terminated_len() {
        // len() now returns string length (excluding null) - like str::len()
        let nt: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"hello\0")).unwrap();
        assert_eq!(nt.len(), 5); // 5 chars (excluding null)

        let empty: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"\0")).unwrap();
        assert_eq!(empty.len(), 0); // no chars

        // WCHAR
        let data: Vec<WCHAR> = vec!['h' as u16, 'i' as u16, 0];
        let nt_wide: NullTerminated<WCHAR> = NullTerminated::try_from(data).unwrap();
        assert_eq!(nt_wide.len(), 2); // 2 chars (excluding null)
    }

    #[test]
    fn null_terminated_len_with_nul() {
        // len_with_nul() returns buffer length (including null)
        let nt: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"hello\0")).unwrap();
        assert_eq!(nt.len_with_nul(), 6); // 5 chars + null

        let empty: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"\0")).unwrap();
        assert_eq!(empty.len_with_nul(), 1); // just null

        // WCHAR
        let data: Vec<WCHAR> = vec!['t' as u16, 'e' as u16, 's' as u16, 't' as u16, 0];
        let nt_wide: NullTerminated<WCHAR> = NullTerminated::try_from(data).unwrap();
        assert_eq!(nt_wide.len_with_nul(), 5); // 4 chars + null
    }

    #[test]
    fn null_terminated_is_empty() {
        let nt: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"hello\0")).unwrap();
        assert!(!nt.is_empty());

        let empty: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"\0")).unwrap();
        assert!(empty.is_empty());
    }

    #[test]
    fn null_terminated_capacity() {
        use std::num::NonZeroUsize;

        // Borrowed: capacity equals len_with_nul
        let data: &[CHAR] = cs(b"test\0");
        let borrowed = NullTerminated::try_from(data).unwrap();
        assert_eq!(borrowed.capacity(), borrowed.len_with_nul());
        assert_eq!(borrowed.capacity(), 5);

        // Owned with specific size
        let size = NonZeroUsize::new(256).unwrap();
        let owned: NullTerminated<CHAR> = NullTerminated::zeroed(size);
        assert!(owned.capacity() >= 256);

        // Owned from String (capacity may be exactly len_with_nul or more)
        let from_string: NullTerminated<CHAR> = "hello".to_string().into();
        assert!(from_string.capacity() >= from_string.len_with_nul());
    }

    #[test]
    fn null_terminated_as_bytes() {
        let data: &[CHAR] = cs(b"hello\0");
        let nt = NullTerminated::try_from(data).unwrap();

        // as_bytes excludes null terminator (common case, like CStr::to_bytes)
        assert_eq!(nt.as_bytes(), cs(b"hello"));
        assert_eq!(nt.as_bytes().len(), 5);

        // Empty string
        let empty: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"\0")).unwrap();
        assert_eq!(empty.as_bytes(), cs(b""));
        assert_eq!(empty.as_bytes().len(), 0);
    }

    #[test]
    fn null_terminated_as_bytes_with_nul() {
        let data: &[CHAR] = cs(b"hello\0");
        let nt = NullTerminated::try_from(data).unwrap();

        // as_bytes_with_nul includes null terminator (like CStr::to_bytes_with_nul)
        assert_eq!(nt.as_bytes_with_nul(), cs(b"hello\0"));
        assert_eq!(nt.as_bytes_with_nul().len(), 6);
    }

    #[test]
    fn null_terminated_from_mut_ptr() {
        // Create mutable data
        let mut data: Vec<CHAR> = b"mutable\0".iter().map(|&b| b as CHAR).collect();
        let ptr: *mut CHAR = data.as_mut_ptr();

        // TryFrom<*mut T> copies the data
        let nt = NullTerminated::try_from(ptr).unwrap();

        // Should be owned (copied)
        assert!(nt.is_owned());
        assert_eq!(nt, "mutable");

        // Modifying original data doesn't affect the NullTerminated
        data[0] = b'X' as CHAR;
        assert_eq!(nt, "mutable"); // Still "mutable", not "Xutable"
    }

    #[test]
    fn null_terminated_from_mut_ptr_wide() {
        let mut data: Vec<WCHAR> = vec!['w' as u16, 'i' as u16, 'd' as u16, 'e' as u16, 0];
        let ptr: *mut WCHAR = data.as_mut_ptr();

        let nt = NullTerminated::try_from(ptr).unwrap();
        assert!(nt.is_owned());
        assert_eq!(nt, "wide");

        // Modify original
        data[0] = 'X' as u16;
        assert_eq!(nt, "wide"); // Unchanged
    }

    #[test]
    fn null_terminated_from_mut_ptr_null() {
        let ptr: *mut CHAR = std::ptr::null_mut();
        let result = NullTerminated::try_from(ptr);
        assert_eq!(result, Err(NullTerminatedError::NullOrEmptyInput));
    }

    #[test]
    fn null_terminated_as_str() {
        let data: &[CHAR] = cs(b"hello, world\0");
        let nt = NullTerminated::try_from(data).unwrap();

        // as_str() is available for CHAR variant
        assert_eq!(nt.as_str(), "hello, world");

        // Empty
        let empty: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"\0")).unwrap();
        assert_eq!(empty.as_str(), "");
    }

    // =====================================================
    // Null-termination validation tests
    // =====================================================

    #[test]
    fn multi_buffer_from_empty_string_slice_has_double_null() {
        // Empty slice should produce valid double-null terminated buffer
        let strings: &[&str] = &[];
        let mb: MultiBuffer<CHAR> = strings.into();

        // Must end with double-null
        let slice = mb.as_slice();
        assert!(
            slice.len() >= 2,
            "Empty multi-buffer must have at least 2 bytes"
        );
        assert_eq!(slice[slice.len() - 2], 0, "Second-to-last must be null");
        assert_eq!(slice[slice.len() - 1], 0, "Last must be null");

        // Should be empty (no strings)
        assert!(mb.is_empty());
        assert_eq!(mb.count(), 0);
    }

    #[test]
    fn multi_buffer_from_empty_string_vec_has_double_null() {
        // Empty Vec<String> should produce valid double-null terminated buffer
        let strings: Vec<String> = vec![];
        let mb: MultiBuffer<CHAR> = strings.into();

        let slice = mb.as_slice();
        assert!(
            slice.len() >= 2,
            "Empty multi-buffer must have at least 2 bytes"
        );
        assert_eq!(slice[slice.len() - 2], 0, "Second-to-last must be null");
        assert_eq!(slice[slice.len() - 1], 0, "Last must be null");

        assert!(mb.is_empty());
        assert_eq!(mb.count(), 0);
    }

    #[test]
    fn multi_buffer_from_single_string_has_double_null() {
        let strings: &[&str] = &["hello"];
        let mb: MultiBuffer<CHAR> = strings.into();

        let slice = mb.as_slice();
        // "hello\0\0" = 7 bytes
        assert_eq!(slice.len(), 7);
        assert_eq!(slice[5], 0, "Null after 'hello'");
        assert_eq!(slice[6], 0, "Trailing null for double-null");

        assert_eq!(mb.count(), 1);
    }

    #[test]
    fn multi_buffer_from_multiple_strings_has_double_null() {
        let strings: &[&str] = &["foo", "bar", "baz"];
        let mb: MultiBuffer<CHAR> = strings.into();

        let slice = mb.as_slice();
        // "foo\0bar\0baz\0\0" = 13 bytes (3+1 + 3+1 + 3+1 + 1)
        assert_eq!(slice.len(), 13);
        assert_eq!(slice[11], 0, "Null after 'baz'");
        assert_eq!(slice[12], 0, "Trailing null for double-null");

        assert_eq!(mb.count(), 3);
    }

    #[test]
    fn multi_buffer_from_string_vec_has_double_null() {
        let strings: Vec<String> = vec!["one".to_string(), "two".to_string()];
        let mb: MultiBuffer<CHAR> = strings.into();

        let slice = mb.as_slice();
        // "one\0two\0\0" = 9 bytes
        assert_eq!(slice.len(), 9);
        assert_eq!(slice[7], 0, "Null after 'two'");
        assert_eq!(slice[8], 0, "Trailing null for double-null");
    }

    #[test]
    fn multi_buffer_from_str_slice_vec_has_double_null() {
        let strings: Vec<&str> = vec!["a", "b"];
        let mb: MultiBuffer<CHAR> = strings.into();

        let slice = mb.as_slice();
        // "a\0b\0\0" = 5 bytes
        assert_eq!(slice.len(), 5);
        assert_eq!(slice[3], 0, "Null after 'b'");
        assert_eq!(slice[4], 0, "Trailing null for double-null");
    }

    #[test]
    fn multi_buffer_wide_from_strings_has_double_null() {
        let strings: &[&str] = &["hi", "bye"];
        let mb: MultiBuffer<WCHAR> = strings.into();

        let slice = mb.as_slice();
        // "hi\0bye\0\0" = 8 WCHARs (2+1 + 3+1 + 1)
        assert_eq!(slice.len(), 8);
        assert_eq!(slice[6], 0, "Null after 'bye'");
        assert_eq!(slice[7], 0, "Trailing null for double-null");
    }

    #[test]
    fn null_terminated_from_slice_requires_null() {
        // Missing null terminator should fail
        let no_null: &[CHAR] = cs(b"missing");
        let result = NullTerminated::try_from(no_null);
        assert_eq!(result, Err(NullTerminatedError::NoNullTerminator));
    }

    #[test]
    fn null_terminated_from_vec_requires_null() {
        let no_null: Vec<CHAR> = b"missing".iter().map(|&b| b as CHAR).collect();
        let result = NullTerminated::try_from(no_null);
        assert_eq!(result, Err(NullTerminatedError::NoNullTerminator));
    }

    #[test]
    fn null_terminated_from_string_always_has_null() {
        // From<String> should always add null terminator
        let nt: NullTerminated<CHAR> = "test".to_string().into();

        let slice = nt.as_bytes_with_nul();
        assert_eq!(slice.len(), 5);
        assert_eq!(slice[4], 0, "Must end with null");
    }

    #[test]
    fn null_terminated_from_empty_string_has_null() {
        let nt: NullTerminated<CHAR> = String::new().into();

        let slice = nt.as_bytes_with_nul();
        assert_eq!(slice.len(), 1);
        assert_eq!(slice[0], 0, "Empty string must still have null");
        assert!(nt.is_empty());
    }

    #[test]
    fn multi_buffer_capacity() {
        // Borrowed: capacity equals slice length
        let data: &[CHAR] = cs(b"a\0b\0\0");
        let borrowed = MultiBuffer::try_from(data).unwrap();
        assert_eq!(borrowed.capacity(), 5);

        // Owned from strings
        let strings: &[&str] = &["hello", "world"];
        let owned: MultiBuffer<CHAR> = strings.into();
        // capacity should be at least the data length
        assert!(owned.capacity() >= owned.as_slice().len());
    }

    #[test]
    fn multi_buffer_capacity_wide() {
        let strings: &[&str] = &["test"];
        let mb: MultiBuffer<WCHAR> = strings.into();

        // "test\0\0" = 6 WCHARs
        assert!(mb.capacity() >= 6);
    }

    #[test]
    fn multi_buffer_eq_trait() {
        // Test that Eq is properly implemented (can be used in HashSet, etc.)
        let data: &[CHAR] = cs(b"a\0b\0\0");
        let mb1 = MultiBuffer::try_from(data).unwrap();
        let mb2 = MultiBuffer::try_from(data).unwrap();

        // Reflexive
        assert_eq!(mb1, mb1);
        // Symmetric
        assert_eq!(mb1, mb2);
        assert_eq!(mb2, mb1);
    }

    #[test]
    fn null_terminated_with_embedded_null_stops_at_first() {
        // Data with embedded null: "hel\0lo\0"
        // The string should stop at the first null
        let data: &[CHAR] = cs(b"hel\0lo\0");
        let nt = NullTerminated::try_from(data).unwrap();

        // len() counts up to first null
        assert_eq!(nt.len(), 3);
        assert_eq!(nt.as_str(), "hel");

        // But len_with_nul returns the full buffer length
        assert_eq!(nt.len_with_nul(), 7);
    }

    #[test]
    fn multi_buffer_with_empty_string_entry() {
        // An empty string in the middle would look like consecutive nulls
        // which terminates the multi-buffer
        // This tests that "a\0\0b\0\0" stops after "a"
        let data: &[CHAR] = cs(b"a\0\0b\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();

        // Should only find "a" - the \0\0 after it terminates
        let strings: Vec<_> = mb.iter().collect();
        assert_eq!(strings.len(), 1);
        assert_eq!(strings[0], "a");
    }

    #[test]
    fn null_terminated_hash() {
        use std::collections::HashSet;

        let nt1: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"hello\0")).unwrap();
        let nt2: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"hello\0")).unwrap();
        let nt3: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"world\0")).unwrap();

        let mut set = HashSet::new();
        set.insert(nt1.clone());

        // Same content should match
        assert!(set.contains(&nt2));
        // Different content should not match
        assert!(!set.contains(&nt3));
    }

    #[test]
    fn null_terminated_ord() {
        let a: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"apple\0")).unwrap();
        let b: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"banana\0")).unwrap();
        let a2: NullTerminated<CHAR> = NullTerminated::try_from(cs(b"apple\0")).unwrap();

        assert!(a < b);
        assert!(b > a);
        assert!(a == a2);
        assert!(a <= a2);
        assert!(a >= a2);

        // Can be sorted
        let mut vec = [b.clone(), a.clone()];
        vec.sort();
        assert_eq!(vec[0], a);
        assert_eq!(vec[1], b);
    }

    #[test]
    fn multi_buffer_hash() {
        use std::collections::HashSet;

        let data1: &[CHAR] = cs(b"a\0b\0\0");
        let data2: &[CHAR] = cs(b"a\0b\0\0");
        let data3: &[CHAR] = cs(b"x\0y\0\0");

        let mb1 = MultiBuffer::try_from(data1).unwrap();
        let mb2 = MultiBuffer::try_from(data2).unwrap();
        let mb3 = MultiBuffer::try_from(data3).unwrap();

        let mut set = HashSet::new();
        set.insert(mb1.clone());

        assert!(set.contains(&mb2));
        assert!(!set.contains(&mb3));
    }

    #[test]
    fn multi_buffer_ord() {
        let data_a: &[CHAR] = cs(b"aaa\0\0");
        let data_b: &[CHAR] = cs(b"bbb\0\0");

        let mb_a = MultiBuffer::try_from(data_a).unwrap();
        let mb_b = MultiBuffer::try_from(data_b).unwrap();

        assert!(mb_a < mb_b);
        assert!(mb_b > mb_a);
    }

    #[test]
    fn multi_buffer_iter_size_hint() {
        // Empty buffer
        let empty: &[CHAR] = cs(b"\0\0");
        let mb_empty = MultiBuffer::try_from(empty).unwrap();
        let iter = mb_empty.iter();
        assert_eq!(iter.size_hint(), (0, Some(0)));

        // Single string "abc\0\0" (5 bytes: 3 chars + 2 nulls)
        let single: &[CHAR] = cs(b"abc\0\0");
        let mb_single = MultiBuffer::try_from(single).unwrap();
        let iter = mb_single.iter();
        let (lower, upper) = iter.size_hint();
        assert!(lower >= 1);
        assert!(upper.unwrap() >= 1);

        // Multiple strings "a\0b\0c\0\0" (7 bytes)
        let multi: &[CHAR] = cs(b"a\0b\0c\0\0");
        let mb_multi = MultiBuffer::try_from(multi).unwrap();
        let iter = mb_multi.iter();
        let (lower, upper) = iter.size_hint();
        assert!(lower >= 1);
        // Upper bound should be at least 3 (the actual count)
        assert!(upper.unwrap() >= 3);
    }

    #[test]
    fn multi_buffer_iter_fused() {
        let data: &[CHAR] = cs(b"a\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();
        let mut iter = mb.iter();

        // First call returns the string
        assert!(iter.next().is_some());
        // Subsequent calls return None
        assert!(iter.next().is_none());
        assert!(iter.next().is_none());
        assert!(iter.next().is_none());
    }

    // Compile-time assertions for Send + Sync
    const _: () = {
        const fn assert_send<T: Send>() {}
        const fn assert_sync<T: Sync>() {}

        // NullTerminated is Send + Sync when T is Send + Sync
        assert_send::<NullTerminated<'static, CHAR>>();
        assert_sync::<NullTerminated<'static, CHAR>>();
        assert_send::<NullTerminated<'static, WCHAR>>();
        assert_sync::<NullTerminated<'static, WCHAR>>();

        // MultiBuffer is Send + Sync when T is Send + Sync
        assert_send::<MultiBuffer<'static, CHAR>>();
        assert_sync::<MultiBuffer<'static, CHAR>>();
        assert_send::<MultiBuffer<'static, WCHAR>>();
        assert_sync::<MultiBuffer<'static, WCHAR>>();
    };

    #[test]
    fn multi_buffer_into_iter() {
        let data: &[CHAR] = cs(b"one\0two\0three\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();

        let strings: Vec<String> = mb.into_iter().collect();
        assert_eq!(strings.len(), 3);
        assert_eq!(strings[0], "one");
        assert_eq!(strings[1], "two");
        assert_eq!(strings[2], "three");
    }

    #[test]
    fn multi_buffer_into_iter_empty() {
        let data: &[CHAR] = cs(b"\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();

        assert!(mb.into_iter().next().is_none());
    }

    #[test]
    fn multi_buffer_into_iter_single() {
        let data: &[CHAR] = cs(b"only\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();

        let strings: Vec<String> = mb.into_iter().collect();
        assert_eq!(strings.len(), 1);
        assert_eq!(strings[0], "only");
    }

    #[test]
    fn multi_buffer_into_iter_wide() {
        let data: Vec<WCHAR> = vec!['a' as u16, 'b' as u16, 0, 'c' as u16, 'd' as u16, 0, 0];
        let mb: MultiBuffer<WCHAR> = MultiBuffer::try_from(data).unwrap();

        let strings: Vec<String> = mb.into_iter().collect();
        assert_eq!(strings.len(), 2);
        assert_eq!(strings[0], "ab");
        assert_eq!(strings[1], "cd");
    }

    #[test]
    fn multi_buffer_into_iter_fused() {
        let data: &[CHAR] = cs(b"x\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();
        let mut iter = mb.into_iter();

        assert_eq!(iter.next(), Some("x".to_string()));
        assert_eq!(iter.next(), None);
        assert_eq!(iter.next(), None);
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn multi_buffer_strings() {
        let data: &[CHAR] = cs(b"alpha\0beta\0gamma\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();

        let strings: Vec<String> = mb.strings().collect();
        assert_eq!(strings.len(), 3);
        assert_eq!(strings[0], "alpha");
        assert_eq!(strings[1], "beta");
        assert_eq!(strings[2], "gamma");
    }

    #[test]
    fn multi_buffer_strings_empty() {
        let data: &[CHAR] = cs(b"\0\0");
        let mb = MultiBuffer::try_from(data).unwrap();

        assert!(mb.strings().next().is_none());
    }

    #[test]
    fn multi_buffer_strings_wide() {
        let strings_input: &[&str] = &["hello", "world"];
        let mb: MultiBuffer<WCHAR> = strings_input.into();

        let strings: Vec<String> = mb.strings().collect();
        assert_eq!(strings.len(), 2);
        assert_eq!(strings[0], "hello");
        assert_eq!(strings[1], "world");
    }

    #[test]
    fn null_terminated_eq_unicode_wide() {
        // "你好" in UTF-16
        let data: Vec<WCHAR> = vec![0x4F60, 0x597D, 0];
        let nt: NullTerminated<WCHAR> = NullTerminated::try_from(data).unwrap();

        assert_eq!(nt, "你好");
        assert_eq!("你好", nt);
        assert_ne!(nt, "hello");
    }

    #[test]
    fn null_terminated_eq_with_trailing_nulls() {
        use std::num::NonZeroUsize;

        let mut buf: NullTerminated<CHAR> = NullTerminated::zeroed(NonZeroUsize::new(100).unwrap());

        unsafe {
            let ptr = buf.as_mut_ptr();
            *ptr = b'h' as CHAR;
            *ptr.add(1) = b'i' as CHAR;
        }

        // Should compare against string content, not full buffer
        assert_eq!(buf, "hi");
        assert_ne!(buf, "hi\0\0\0");
    }

    #[test]
    fn null_terminated_eq_different_buffer_sizes() {
        use std::num::NonZeroUsize;

        // Create from string (minimal buffer)
        let nt1: NullTerminated<CHAR> = "hello".to_string().into();

        // Create from zeroed buffer (large buffer)
        let mut nt2: NullTerminated<CHAR> = NullTerminated::zeroed(NonZeroUsize::new(100).unwrap());
        unsafe {
            let ptr = nt2.as_mut_ptr();
            for (i, &b) in b"hello".iter().enumerate() {
                *ptr.add(i) = b as CHAR;
            }
        }

        // Different buffer sizes, same content - should be equal
        assert_ne!(nt1.len_with_nul(), nt2.len_with_nul());
        assert_eq!(nt1, nt2);
    }

    #[test]
    fn null_terminated_hash_consistent_with_eq() {
        use std::collections::HashSet;
        use std::num::NonZeroUsize;

        let nt1: NullTerminated<CHAR> = "test".to_string().into();

        let mut nt2: NullTerminated<CHAR> = NullTerminated::zeroed(NonZeroUsize::new(50).unwrap());
        unsafe {
            let ptr = nt2.as_mut_ptr();
            for (i, &b) in b"test".iter().enumerate() {
                *ptr.add(i) = b as CHAR;
            }
        }

        // Equal values should hash the same
        assert_eq!(nt1, nt2);

        let mut set = HashSet::new();
        set.insert(nt1);
        assert!(set.contains(&nt2));
    }

    #[test]
    fn null_terminated_ord_consistent_with_eq() {
        use std::num::NonZeroUsize;

        let nt1: NullTerminated<CHAR> = "abc".to_string().into();

        let mut nt2: NullTerminated<CHAR> = NullTerminated::zeroed(NonZeroUsize::new(50).unwrap());
        unsafe {
            let ptr = nt2.as_mut_ptr();
            for (i, &b) in b"abc".iter().enumerate() {
                *ptr.add(i) = b as CHAR;
            }
        }

        // Equal values should compare as equal in ordering
        assert_eq!(nt1.cmp(&nt2), std::cmp::Ordering::Equal);
    }

    #[test]
    fn multi_buffer_skips_empty_strings() {
        // Empty strings would create accidental double-null terminators
        let strings: &[&str] = &["hello", "", "world"];
        let mb: MultiBuffer<CHAR> = strings.into();

        // Empty string should be skipped, not corrupt the buffer
        let result: Vec<String> = mb.strings().collect();
        assert_eq!(result.len(), 2);
        assert_eq!(result[0], "hello");
        assert_eq!(result[1], "world");
    }

    #[test]
    fn multi_buffer_all_empty_strings() {
        let strings: &[&str] = &["", "", ""];
        let mb: MultiBuffer<CHAR> = strings.into();

        // All empty strings skipped = empty buffer
        assert!(mb.is_empty());
        assert_eq!(mb.count(), 0);
    }

    #[test]
    fn null_terminated_from_uchar_array() {
        // b"..." literals are &[u8; N] = &[UCHAR; N], so this exercises the new impl
        let nt = NullTerminated::<CHAR>::try_from(b"hello\0");
        assert!(nt.is_ok());
        let nt = nt.unwrap();
        assert!(nt.is_borrowed()); // zero-copy
        assert_eq!(nt, "hello");
    }

    #[test]
    fn null_terminated_from_uchar_array_empty() {
        let nt = NullTerminated::<CHAR>::try_from(b"\0");
        assert!(nt.is_ok());
        let nt = nt.unwrap();
        assert!(nt.is_empty());
        assert_eq!(nt, "");
    }

    #[test]
    fn null_terminated_from_uchar_array_no_null() {
        let result = NullTerminated::<CHAR>::try_from(b"hello");
        assert_eq!(result, Err(NullTerminatedError::NoNullTerminator));
    }

    #[test]
    fn null_terminated_from_uchar_array_invalid_char() {
        // 0x80 = 128, one above the valid 7-bit ASCII range
        let result = NullTerminated::<CHAR>::try_from(b"\x80hi\0");
        assert_eq!(result, Err(NullTerminatedError::InvalidCharacter));
    }

    #[test]
    fn null_terminated_from_uchar_array_max_valid() {
        // 0x7F = 127, highest valid value
        let result = NullTerminated::<CHAR>::try_from(b"\x7f\0");
        assert!(result.is_ok());
    }

    #[test]
    fn null_terminated_from_uchar_array_min_invalid() {
        // 0x80 = 128, lowest invalid value
        let result = NullTerminated::<CHAR>::try_from(b"\x80\0");
        assert_eq!(result, Err(NullTerminatedError::InvalidCharacter));
    }

    #[test]
    fn null_terminated_from_uchar_slice() {
        let bytes: &[UCHAR] = b"world\0";
        let nt = NullTerminated::<CHAR>::try_from(bytes);
        assert!(nt.is_ok());
        let nt = nt.unwrap();
        assert!(nt.is_borrowed());
        assert_eq!(nt, "world");
    }

    #[test]
    fn null_terminated_from_uchar_slice_invalid_char() {
        let bytes: &[UCHAR] = b"caf\xe9\0"; // 'é' = 0xE9, out of range
        let result = NullTerminated::<CHAR>::try_from(bytes);
        assert_eq!(result, Err(NullTerminatedError::InvalidCharacter));
    }

    #[test]
    fn null_terminated_from_uchar_vec() {
        let vec: Vec<UCHAR> = b"owned\0".to_vec();
        let nt = NullTerminated::<CHAR>::try_from(vec);
        assert!(nt.is_ok());
        let nt = nt.unwrap();
        assert!(nt.is_owned());
        assert_eq!(nt, "owned");
    }

    #[test]
    fn null_terminated_from_uchar_vec_no_null() {
        let vec: Vec<UCHAR> = b"missing".to_vec();
        let result = NullTerminated::<CHAR>::try_from(vec);
        assert_eq!(result, Err(NullTerminatedError::NoNullTerminator));
    }

    #[test]
    fn null_terminated_from_uchar_vec_invalid_char() {
        let vec: Vec<UCHAR> = vec![0xFF, b'o', b'o', 0];
        let result = NullTerminated::<CHAR>::try_from(vec);
        assert_eq!(result, Err(NullTerminatedError::InvalidCharacter));
    }

    #[test]
    fn null_terminated_from_uchar_nt_borrowed() {
        let uchar_nt: NullTerminated<UCHAR> =
            NullTerminated::try_from(b"test\0".as_slice()).unwrap();
        assert!(uchar_nt.is_borrowed());

        let char_nt = NullTerminated::<CHAR>::try_from(uchar_nt);
        assert!(char_nt.is_ok());
        let char_nt = char_nt.unwrap();
        assert!(char_nt.is_borrowed());
        assert_eq!(char_nt, "test");
    }

    #[test]
    fn null_terminated_from_uchar_nt_owned() {
        let vec: Vec<UCHAR> = b"owned\0".to_vec();
        let uchar_nt: NullTerminated<UCHAR> = NullTerminated::try_from(vec).unwrap();
        assert!(uchar_nt.is_owned());

        let char_nt = NullTerminated::<CHAR>::try_from(uchar_nt);
        assert!(char_nt.is_ok());
        let char_nt = char_nt.unwrap();
        assert!(char_nt.is_owned());
        assert_eq!(char_nt, "owned");
    }

    #[test]
    fn null_terminated_from_uchar_nt_invalid_char() {
        let uchar_nt: NullTerminated<UCHAR> =
            NullTerminated::try_from(b"\x90test\0".as_slice()).unwrap();
        let result = NullTerminated::<CHAR>::try_from(uchar_nt);
        assert_eq!(result, Err(NullTerminatedError::InvalidCharacter));
    }

    #[test]
    fn null_terminated_as_mut_slice_promotes_borrowed_to_owned() {
        let data: Vec<WCHAR> = vec![1u16, 2, 0];
        let slice: &[WCHAR] = data.as_slice();
        let mut nt = NullTerminated::<WCHAR>::try_from(slice).unwrap();
        assert!(nt.is_borrowed());

        let s = nt.as_mut_slice();
        assert_eq!(s.len(), 3);
        s[0] = 99;

        assert!(nt.is_owned());
        assert_eq!(nt.as_bytes_with_nul(), &[99u16, 2, 0]);
    }

    #[test]
    fn null_terminated_as_mut_slice_owned_zeroed() {
        use std::num::NonZeroUsize;

        let mut nt = NullTerminated::<WCHAR>::zeroed(NonZeroUsize::new(8).unwrap());
        assert_eq!(nt.as_mut_slice().len(), 8);

        let buf = nt.as_mut_slice();
        buf[0] = 'h' as u16;
        buf[1] = 'i' as u16;
        // index 2 stays 0 (null terminator), rest of the buffer is also zeroed

        nt.shrink_to_null();
        assert_eq!(nt.len(), 2);
        assert_eq!(nt.len_with_nul(), 3);
        assert_eq!(nt, "hi");
    }

    #[test]
    fn null_terminated_as_mut_slice_round_trip_ffi_shape() {
        // Simulate an FFI function that fills a caller-provided &mut [u16] with
        // a wide string + null terminator.
        fn write_wide(out: &mut [WCHAR], chars: &str) -> usize {
            let mut written = 0;
            for (slot, ch) in out.iter_mut().zip(chars.chars()) {
                *slot = ch as u16;
                written += 1;
            }
            if written < out.len() {
                out[written] = 0;
            }
            written
        }

        let arr: [WCHAR; 4] = [0; 4];
        let mut nt = NullTerminated::<WCHAR>::try_from(arr.as_slice()).unwrap();
        let n = write_wide(nt.as_mut_slice(), "abc");
        assert_eq!(n, 3);

        nt.shrink_to_null();
        assert_eq!(format!("{nt}"), "abc");
    }

    #[test]
    fn null_terminated_from_str_wide_matches_string() {
        let from_str = NullTerminated::<WCHAR>::from("hello");
        let from_string = NullTerminated::<WCHAR>::from(String::from("hello"));
        assert_eq!(
            from_str.as_bytes_with_nul(),
            from_string.as_bytes_with_nul()
        );
    }

    #[test]
    fn null_terminated_from_cow_borrowed_wide_matches_string() {
        use std::borrow::Cow;

        let from_cow = NullTerminated::<WCHAR>::from(Cow::Borrowed("hello"));
        let from_string = NullTerminated::<WCHAR>::from(String::from("hello"));
        assert_eq!(
            from_cow.as_bytes_with_nul(),
            from_string.as_bytes_with_nul()
        );
    }

    #[test]
    fn null_terminated_from_cow_owned_wide_matches_string() {
        use std::borrow::Cow;

        let from_cow = NullTerminated::<WCHAR>::from(Cow::Owned(String::from("hello")));
        let from_string = NullTerminated::<WCHAR>::from(String::from("hello"));
        assert_eq!(
            from_cow.as_bytes_with_nul(),
            from_string.as_bytes_with_nul()
        );
    }

    #[test]
    fn null_terminated_from_str_wide_lengths() {
        let nt = NullTerminated::<WCHAR>::from("hello");
        assert_eq!(nt.len(), 5);
        assert_eq!(nt.len_with_nul(), 6);
        assert_eq!(*nt.as_bytes_with_nul().last().unwrap(), 0u16);
    }

    #[test]
    fn null_terminated_from_str_wide_empty() {
        let nt = NullTerminated::<WCHAR>::from("");
        assert_eq!(nt.len(), 0);
        assert_eq!(nt.len_with_nul(), 1);
        assert_eq!(nt.as_bytes_with_nul(), &[0u16]);
    }

    #[test]
    fn null_terminated_from_str_char_ascii() {
        let nt = NullTerminated::<CHAR>::from("hello");
        assert_eq!(nt.len(), 5);
        assert_eq!(nt.len_with_nul(), 6);
        assert_eq!(nt, "hello");
        assert_eq!(nt, NullTerminated::<CHAR>::from(String::from("hello")));
    }

    #[test]
    fn null_terminated_from_cow_path_to_string_lossy_shape() {
        // Mirrors the motivating call site: `path.to_string_lossy()` returns
        // `Cow<'_, str>` and callers should be able to feed it directly.
        use std::borrow::Cow;

        let lossy: Cow<'_, str> = Cow::Borrowed("C:\\Windows");
        let nt = NullTerminated::<WCHAR>::from(lossy);
        assert_eq!(nt, "C:\\Windows");
    }

    #[test]
    fn null_terminated_uchar_array_delegates_to_slice() {
        // Verify that the array impl and the slice impl produce identical results
        let arr: &[UCHAR; 7] = b"hello\0x"; // Note: no trailing null but has \0 in middle
        let slice: &[UCHAR] = arr.as_slice();
        assert_eq!(
            NullTerminated::<CHAR>::try_from(arr),
            NullTerminated::<CHAR>::try_from(slice),
        );
    }
}
