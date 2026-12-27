//! `cargo fuzz run html`: see `kit/fuzz/src/lib.rs`.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| (decker_fuzz::READERS[6].1)(data));
