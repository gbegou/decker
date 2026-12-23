//! Stands for the tiny program a terminal starts: it starts `deckerw.exe`, waits, and gives its
//! exit code. The two are tied by a job: when this one is ended, so is the other, but not the
//! programs that one started.

use std::process::{Command, ExitCode};

/// Hands the arguments over.
fn main() -> ExitCode {
    let program = std::env::current_exe().unwrap().with_file_name("deckerw.exe");
    let mut child = match Command::new(&program).args(std::env::args_os().skip(1)).spawn() {
        Ok(child) => child,
        Err(error) => {
            eprintln!("decker: {} cannot be started: {error}", program.display());
            return ExitCode::FAILURE;
        }
    };
    #[cfg(windows)]
    let _job = {
        use std::os::windows::io::AsRawHandle;
        let mut limits = win32job::ExtendedLimitInfo::new();
        limits.limit_kill_on_job_close().limit_silent_breakaway_ok();
        let job = win32job::Job::create_with_limit_info(&limits).unwrap();
        job.assign_process(child.as_raw_handle() as isize).unwrap();
        job
    };
    let code = child.wait().ok().and_then(|status| status.code()).unwrap_or(1);
    std::process::exit(code)
}
