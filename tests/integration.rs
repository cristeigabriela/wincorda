#![cfg(windows)]

#[cfg(test)]
mod tests {
    use std::{ffi::OsStr, num::NonZeroUsize, path::PathBuf, ptr::null_mut};

    use winapi::{
        shared::minwindef::MAX_PATH,
        um::{
            libloaderapi::{GetModuleFileNameA, GetModuleFileNameW},
            processenv::{GetCommandLineW, GetEnvironmentStrings, GetEnvironmentStringsW},
        },
    };
    use wincorda::prelude::*;

    #[test]
    fn get_module_filename_zeroed() {
        // Prepare the data.
        let size = NonZeroUsize::new(MAX_PATH * 2).unwrap();
        let mut buf = NullTerminated::zeroed(size);

        let res = unsafe { GetModuleFileNameA(null_mut(), buf.as_mut_ptr() as _, size.get() as _) };
        assert!(res != 0, "GetModuleFileNameA failed");

        // IMPORTANT: it is good that you make sure the underlying buffer is shrunk
        // after being written to.
        buf.shrink_to_null();

        // Should be .exe file.
        assert!(
            PathBuf::from(buf.as_ref()).extension() == Some(OsStr::new("exe")),
            "Expected executable"
        );
    }

    #[test]
    fn get_module_filename_zeroed_wide() {
        // Prepare the data.
        let size = NonZeroUsize::new(MAX_PATH * 2).unwrap();
        let mut buf = NullTerminated::zeroed(size);

        let res = unsafe { GetModuleFileNameW(null_mut(), buf.as_mut_ptr(), size.get() as _) };
        assert!(res != 0, "GetModuleFileNameW failed");

        // IMPORTANT: it is good that you make sure the underlying buffer is shrunk
        // after being written to.
        buf.shrink_to_null();

        // Should be .exe file.
        assert!(
            String::from(buf).to_ascii_lowercase().ends_with(".exe"),
            "Expected executable"
        );
    }

    #[test]
    fn environment_block() {
        let mb = MultiBuffer::try_from(unsafe { GetEnvironmentStrings() as *const CHAR });
        assert!(
            mb.is_ok(),
            "Could not create MultiBuffer from environment strings"
        );

        let mb = mb.unwrap();
        let mut strings = mb.iter();
        // Equivalent of `$env:OS`.
        let has_os_env = strings.any(|x| String::from(x).to_lowercase() == "os=windows_nt");
        assert!(
            has_os_env,
            "Could not find OS environment variable in process"
        );
    }

    #[test]
    fn environment_block_wide() {
        let mb = MultiBuffer::try_from(unsafe { GetEnvironmentStringsW() as *const WCHAR });
        assert!(
            mb.is_ok(),
            "Could not create MultiBuffer from wide environment strings"
        );

        let mb = mb.unwrap();
        let mut strings = mb.iter();
        // Equivalent of `$env:OS`.
        let has_os_env = strings.any(|x| String::from(x).to_lowercase() == "os=windows_nt");
        assert!(
            has_os_env,
            "Could not find OS environment variable in process (wide)"
        );
    }

    #[test]
    fn command_line() {
        // WARNING: creating a [`NullTerminated`] from a `*mut T` copies the contents at the time of creation.
        let nt = NullTerminated::try_from(unsafe { GetCommandLineW() });
        assert!(
            nt.is_ok(),
            "Could not create NullTerminated from command line"
        );
    }
}
