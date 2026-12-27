//! `cargo fuzz run code`: see `kit/fuzz/src/lib.rs`.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| (decker_fuzz::READERS[12].1)(data));
