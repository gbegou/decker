//! Stands for decker itself: a program of the windows kind that also has commands.
#![windows_subsystem = "windows"]

use std::io::{Read, Write};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

/// Does what the first word says.
fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    // A terminal started us through `decker.exe`: its console becomes ours, for Control+C and the
    // width of the lines. There is none when a window or a pipe started us.
    #[cfg(windows)]
    let attached = winsafe::AttachConsole(winsafe::PidParent::Parent).is_ok();
    #[cfg(not(windows))]
    let attached = false;
    match words.first().map(String::as_str) {
        Some("say") => println!("said é, console {attached}, words {:?}", &words[1..]),
        Some("fail") => {
            eprintln!("failed on purpose");
            return ExitCode::from(3);
        }
        Some("echo") => {
            let mut text = String::new();
            let _ = std::io::stdin().read_to_string(&mut text);
            print!("{text}");
        }
        // Stays, after starting a program that must outlive the one that started it.
        Some("stay") => {
            let child = Command::new(std::env::current_exe().unwrap())
                .args(["outlive", &words[1]])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            println!("ready {}", child.is_ok());
            let _ = std::io::stdout().flush();
            std::thread::sleep(Duration::from_secs(20));
            let _ = std::fs::write(format!("{}.stayed", words[1]), "x");
        }
        Some("outlive") => {
            std::thread::sleep(Duration::from_secs(6));
            let _ = std::fs::write(format!("{}.outlived", words[1]), "x");
        }
        #[cfg(windows)]
        Some("identity") => {
            let set = winsafe::SetCurrentProcessExplicitAppUserModelID("org.decker.write");
            println!("{set:?} {:?}", winsafe::GetCurrentProcessExplicitAppUserModelID());
        }
        _ => println!("nothing asked"),
    }
    ExitCode::SUCCESS
}
