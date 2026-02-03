# wincorda

> **win** (Windows) + **corda** (string)

A **Rust** library for **Windows** strings.

## Examples

Null terminated string from **const** pointer:
```rust
use wincorda::prelude::*;

let data: *const CHAR = b"hello, world!\0" as _;
let nt = NullTerminated::try_from(data).unwrap();
assert_eq!(nt, "hello, world!");
```
> This will **borrow** the data at the time of the `try_from`, and they may later become owned depending on API usage.

---

Null terminated string from **mutable** pointer:
```rust
use wincorda::prelude::*;
use winapi::um::processenv::GetCommandLineW;

let nt = NullTerminated::try_from(unsafe { GetCommandLineW() });
```
> This will **copy** the underlying contents at the time of the `try_from` to avoid working with inconsistent data.

---

Passing null terminated string buffer to APIs that take **mutable** pointers:
```rust
use std::num::NonZeroUsize;
use std::ptr::null_mut;
use wincorda::prelude::*;
use winapi::{um::libloaderapi::GetModuleFileNameA, shared::minwindef::MAX_PATH};

let size = NonZeroUsize::new(MAX_PATH * 2).unwrap();
let mut buf = NullTerminated::<CHAR>::zeroed(size);
let res = unsafe { GetModuleFileNameA(null_mut(), buf.as_mut_ptr() as _, size.get() as _) };

// RECOMMENDED: shrink buffer capacity at null
buf.shrink_to_null();
```
> **WARNING**: calling `NullTerminated::as_mut_ptr` guarantees that the underlying contents will become **owned**.
> 
> If you're asked for a **mutable** pointer by an API, but you know **for sure** that the contents will not be changed in the operation, you may choose to instead use `NullTerminated::as_ptr` and then a cast to `*const T`.

---

Multi string (`REG_MULTI_SZ`/environment/ImGui UI/etc, double-null-terminated style) buffer from **const** pointer:
```rust
use wincorda::prelude::*;
use winapi::um::processenv::GetEnvironmentStrings;

let mb = MultiBuffer::try_from(unsafe { GetEnvironmentStrings() as *const CHAR }).unwrap();

for entry in mb.iter() {
    // `entry` is `NullTerminated`.
    println!("{entry}");
}
```

## Support

- **Null-terminated strings**
- **Double-null-terminated multi-buffer** of null-terminated strings (e.g. environment)

## License

[The Unlicense](./LICENSE)