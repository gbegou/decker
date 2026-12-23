//! The build step of the program: Tauri reads `tauri.conf.json`, checks the permissions
//! in `capabilities/`, and puts the icon in the program.
//!
//! On Windows with the GNU toolchain that conda installs (a setup that needs no
//! administrator rights), Tauri looks for a tool called `windres` to embed the icon,
//! but conda only has it under a longer name. [`provide_windres`] gives it the short
//! one for the time of the build.
//!
//! Without the windows (the feature `apps` off) there is nothing to do.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The name conda gives the tools of the GNU toolchain for Windows.
const PREFIX: &str = "x86_64-w64-mingw32-";

/// Where the build step starts.
fn main() {
    if env::var("HOST").is_ok_and(|host| host.ends_with("windows-gnu")) {
        provide_windres();
    }
    // The icons go into the program at compile time: build again when they change,
    // which Cargo would not see by itself.
    println!("cargo:rerun-if-changed=icons");
    #[cfg(feature = "apps")]
    tauri_build::build();
}

/// The first folder of the `PATH` that holds a file with this name.
fn on_path(path: &std::ffi::OsStr, name: &str) -> Option<PathBuf> {
    env::split_paths(path).map(|folder| folder.join(name)).find(|file| file.is_file())
}

/// Makes `windres` (and the `gcc` it calls) available under their plain names, from
/// conda's prefixed ones, in a folder of the build put first on the `PATH`.
fn provide_windres() {
    if Command::new("windres").arg("--version").output().is_ok() {
        return;
    }
    let Some(path) = env::var_os("PATH") else { return };
    let Some(prefixed) = on_path(&path, &format!("{PREFIX}windres.exe")) else {
        println!("cargo:warning=no windres on the PATH: the icon cannot be put in the program");
        return;
    };
    let Some(out) = env::var_os("OUT_DIR") else { return };
    let shims = Path::new(&out).join("windres-shim");
    let copied = std::fs::create_dir_all(&shims).and_then(|()| std::fs::copy(&prefixed, shims.join("windres.exe")));
    if copied.is_err() {
        println!("cargo:warning=could not copy {} into the build folder", prefixed.display());
        return;
    }
    // `windres` runs a bare `gcc`, which conda does not have either: a small script
    // with that name passes its arguments to the prefixed compiler.
    if Command::new("gcc").arg("--version").output().is_err() {
        if let Some(gcc) = on_path(&path, &format!("{PREFIX}gcc.exe")) {
            let script = format!("@echo off\r\n\"{}\" %*\r\n", gcc.display());
            if std::fs::write(shims.join("gcc.bat"), script).is_err() {
                println!("cargo:warning=could not write the gcc script in the build folder");
            }
        }
    }
    if let Ok(longer) = env::join_paths(std::iter::once(shims).chain(env::split_paths(&path))) {
        // The tools Tauri starts from this build step inherit this `PATH`.
        env::set_var("PATH", longer);
    }
}
