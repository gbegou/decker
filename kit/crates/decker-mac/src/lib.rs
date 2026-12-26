//! decker on a Mac: one library, `libdecker_mac.dylib`, that the four apps share.
//!
//! A Mac app is a folder (`decker Stage.app`), and macOS takes its name, its icon, its place in the
//! Dock and the files it opens from the folder of the program that runs. So each app has a program of
//! its own, very small (`launcher.c`), that loads this library, kept once in `decker Write.app`, and
//! calls `decker_main`. The other ways were tried on a Mac (`docs/dev/installer.md`): a program that
//! *becomes* the shared one is taken for the app that holds it, and a link to it inside the bundle
//! is refused by the signature.
//!
//! **This is the one place of decker that lifts the rule against `unsafe` code.** The rule counts a
//! function with a plain name (`no_mangle`), because two functions of one name in a program would be
//! mixed up. Nothing else here has a plain name, and the function does nothing unsafe.
//!
//! On the other systems this crate is empty.

/// Does what the app was started for, and gives the exit code of the program. The words of the
/// command line are not passed: Rust asks the system for them.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn decker_main() -> i32 {
    // A failure must not go through the C program: it ends here, with the code of a Rust program.
    std::panic::catch_unwind(decker::start).map_or(101, |well| i32::from(!well))
}
