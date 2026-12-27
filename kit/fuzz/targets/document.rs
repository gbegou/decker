//! `cargo fuzz run document`: see `kit/fuzz/src/lib.rs`.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| (decker_fuzz::READERS[7].1)(data));
