//! `cargo fuzz run powerpoint`: see `kit/fuzz/src/lib.rs`.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| (decker_fuzz::READERS[1].1)(data));

// Most of what the usual damage gives is no XML: half of the time, whole elements are moved instead.
libfuzzer_sys::fuzz_mutator!(|data: &mut [u8], size: usize, most: usize, seed: u32| {
    if seed.is_multiple_of(2) {
        return libfuzzer_sys::fuzzer_mutate(data, size, most);
    }
    let made = decker_fuzz::office_input(decker_fuzz::powerpoint_parts(), &data[..size], most, seed);
    data[..made.len()].copy_from_slice(&made);
    made.len()
});
