//! What a Rust program finds when it is a library that a C program starts.
/// Called by the launcher.
#[no_mangle]
pub extern "C" fn decker_main(_count: i32, _words: *const *const u8) -> i32 {
    println!("SHAPE rust: arguments {:?}, program {:?}, thread {:?}", std::env::args().collect::<Vec<_>>(), std::env::current_exe(), std::thread::current().name());
    let caught = std::panic::catch_unwind(|| panic!("on purpose")).is_err();
    println!("SHAPE rust: a panic is caught {caught}");
    7
}
