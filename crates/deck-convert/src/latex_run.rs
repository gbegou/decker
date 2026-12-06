//! Running LaTeX on an exported project: the programs of the TeX
//! distribution installed on the computer, run as many times as the
//! references need, with what went wrong read from the log.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The LaTeX programs looked for, in the order they are preferred.
pub const PROGRAMS: [&str; 3] = ["pdflatex", "lualatex", "xelatex"];

/// The longest one run of a program may take.
const TIMEOUT: Duration = Duration::from_secs(180);

/// What compiling a project gave.
#[derive(Debug, Clone, PartialEq)]
pub struct LatexRun {
    /// The program that typeset it (`pdflatex`…).
    pub program: String,
    /// The PDF, when one was made (LaTeX makes one despite some errors).
    pub pdf: Option<PathBuf>,
    /// The errors of the last run, as the log tells them, one per entry.
    pub errors: Vec<String>,
    /// What stays unresolved or doubtful after the last run: references,
    /// citations, missing characters, the bibliography program's errors.
    pub warnings: Vec<String>,
    /// How many times the LaTeX program ran.
    pub runs: usize,
    pub seconds: f64,
}

fn command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        // No console window flashes behind the editor.
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
}

/// Whether a program answers on this computer.
pub fn found(program: &str) -> bool {
    command(program)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The LaTeX program to typeset `tex` with: one that reads system fonts
/// when the source asks for them, else the first one installed.
pub fn program_for(tex: &str) -> Option<&'static str> {
    let fonts = ["{fontspec}", "{unicode-math}", "{polyglossia}"].iter().any(|p| tex.contains(p));
    let order: &[&str] = if fonts { &["lualatex", "xelatex"] } else { &PROGRAMS };
    order.iter().copied().find(|p| found(p))
}

/// Runs a program in `dir`, without a terminal; `None` when it cannot be
/// started, and whether it ended well otherwise. A run that takes too long
/// is stopped.
fn run(program: &str, arguments: &[&str], dir: &Path) -> Option<bool> {
    let mut child = command(program)
        .args(arguments)
        .current_dir(dir)
        // Long lines of the log are not cut: file names and messages stay whole.
        .env("max_print_line", "1000")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status.success()),
            Ok(None) if start.elapsed() > TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return Some(false);
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => return Some(false),
        }
    }
}

fn read(path: &Path) -> String {
    std::fs::read(path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default()
}

/// What tells one state of the `.bib` files of a folder from another.
fn bib_sum(dir: &Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut files: Vec<PathBuf> =
        std::fs::read_dir(dir).map(|entries| entries.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    files.retain(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("bib")));
    files.sort();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for file in files {
        file.file_name().hash(&mut hasher);
        std::fs::read(&file).unwrap_or_default().hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

/// The errors of a LaTeX log: each `! message` (or `file:line: message`)
/// with the line of the source it stopped at.
pub fn log_errors(log: &str) -> Vec<String> {
    let lines: Vec<&str> = log.lines().collect();
    let mut out: Vec<String> = vec![];
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let file_line = line.split_once(": ").is_some_and(|(head, _)| {
            head.rsplit_once(':').is_some_and(|(file, n)| file.contains('.') && n.parse::<u32>().is_ok())
        });
        if line.starts_with("! ") || file_line {
            let mut message = line.trim_start_matches("! ").to_string();
            // The place: `l.12 \foo`, a few lines further.
            if let Some(place) = lines[i + 1..].iter().take(12).find(|l| l.starts_with("l.")) {
                let (number, rest) = place[2..].split_once(' ').unwrap_or((&place[2..], ""));
                if !file_line {
                    message.push_str(&format!(" (line {number})"));
                }
                let rest = rest.trim();
                if !rest.is_empty() {
                    let shown: String = rest.chars().rev().take(60).collect::<Vec<_>>().into_iter().rev().collect();
                    message.push_str(&format!(": {shown}"));
                }
            }
            if !out.contains(&message) {
                out.push(message);
            }
        }
        i += 1;
    }
    out
}

/// What a log says is unresolved or missing after the last run.
pub fn log_warnings(log: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for line in log.lines() {
        let kept = (line.starts_with("LaTeX Warning: Reference") && line.contains("undefined"))
            || (line.starts_with("LaTeX Warning: Citation") && line.contains("undefined"))
            || (line.contains("Warning: Citation") && line.contains("undefined"))
            || line.starts_with("Missing character:")
            || (line.starts_with("LaTeX Warning: File") && line.contains("not found"))
            || line.starts_with("LaTeX Font Warning: Font shape") && line.contains("undefined");
        if kept {
            let text = line.trim_start_matches("LaTeX Warning: ").trim_start_matches("Package natbib Warning: ");
            let text = text.split(" on input line").next().unwrap_or(text).trim_end_matches('.').to_string();
            if !out.contains(&text) {
                out.push(text);
            }
        }
    }
    out
}

/// Typesets `main` (a `.tex` file of `dir`) with `program`: LaTeX, the
/// bibliography program when the document cites, then LaTeX again until
/// the references settle. The files LaTeX leaves in `dir` are kept, so
/// that the next time is shorter.
pub fn compile(dir: &Path, main: &str, program: &str) -> Result<LatexRun, String> {
    let start = Instant::now();
    let stem = main.trim_end_matches(".tex");
    let arguments = ["-interaction=nonstopmode", "-file-line-error", main];
    let file = |extension: &str| dir.join(format!("{stem}.{extension}"));
    let pdf = file("pdf");
    let _ = std::fs::remove_file(&pdf);
    let before = read(&file("aux"));
    let mut runs = 0;
    let mut latex = || -> Result<(bool, String), String> {
        runs += 1;
        let ok = run(program, &arguments, dir).ok_or_else(|| format!("{program} cannot be started"))?;
        Ok((ok, read(&file("log"))))
    };
    let (mut ok, mut log) = latex()?;
    let mut warnings = vec![];
    let aux = read(&file("aux"));
    // The bibliography: BibTeX reads the citations of the first run, biber
    // those of biblatex.
    let mut again = aux != before;
    if file("bcf").is_file() && found("biber") {
        if run("biber", &[stem], dir) != Some(true) {
            warnings.push("biber reports errors: see the bibliography".to_string());
        }
        again = true;
    } else if aux.contains("\\bibdata") && aux.contains("\\citation") {
        // Only when the citations or the entries changed since the last time.
        let sum = bib_sum(dir);
        let fresh = aux == before && file("bbl").is_file() && read(&file("bibsum")) == sum;
        if fresh {
        } else if !found("bibtex") {
            warnings.push("bibtex is not installed: the references are not listed".to_string());
        } else {
            if run("bibtex", &[stem], dir) != Some(true) {
                let blg = read(&file("blg"));
                let first = blg.lines().find(|l| l.contains("error") || l.starts_with("I couldn't")).unwrap_or("");
                warnings.push(format!("bibtex reports errors: {first}").trim_end_matches(": ").to_string());
            }
            let _ = std::fs::write(file("bibsum"), sum);
            again = true;
        }
    }
    // Again while LaTeX asks for it: the bibliography, then the references.
    let asks =
        |log: &str| log.contains("Rerun to get") || log.contains("Rerun LaTeX") || log.contains("may have changed");
    let mut left = 3;
    while pdf.is_file() && left > 0 && (again || asks(&log)) {
        (ok, log) = latex()?;
        again = false;
        left -= 1;
    }
    let mut errors = log_errors(&log);
    if !ok && errors.is_empty() {
        errors.push(format!("{program} stopped without saying why: see {stem}.log"));
    }
    warnings.extend(log_warnings(&log));
    Ok(LatexRun {
        program: program.to_string(),
        pdf: pdf.is_file().then_some(pdf),
        errors,
        warnings,
        runs,
        seconds: start.elapsed().as_secs_f64(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_errors_and_warnings_of_a_log() {
        let log =
            "This is pdfTeX\n(./main.tex\n! Undefined control sequence.\nl.12 Some \\wrong\n               command\n\
                   ./main.tex:20: Missing $ inserted.\n<inserted text>\n                $\nl.20 a_b\n\n\
                   ! Undefined control sequence.\nl.12 Some \\wrong\n\
                   LaTeX Warning: Reference `fig:tank' on page 1 undefined on input line 30.\n\
                   LaTeX Warning: Citation `smith' on page 2 undefined on input line 31.\n\
                   Missing character: There is no é in font cmr10!\n\
                   LaTeX Warning: Label(s) may have changed. Rerun to get cross-references right.\n";
        assert_eq!(
            log_errors(log),
            vec!["Undefined control sequence. (line 12): Some \\wrong", "./main.tex:20: Missing $ inserted.: a_b"]
        );
        assert_eq!(
            log_warnings(log),
            vec![
                "Reference `fig:tank' on page 1 undefined",
                "Citation `smith' on page 2 undefined",
                "Missing character: There is no é in font cmr10!"
            ]
        );
        assert!(log_errors("all fine\n").is_empty());
    }

    #[test]
    fn a_document_is_typeset_as_often_as_it_needs() {
        if !found("pdflatex") {
            eprintln!("pdflatex is not installed: running it is not checked");
            return;
        }
        assert!(!found("no-such-latex-program"));
        assert_eq!(program_for("\\documentclass{article}"), Some("pdflatex"));
        let dir = std::env::temp_dir().join(format!("decker-latex-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let tex = "\\documentclass{article}\n\\begin{document}\n\\section{One}\\label{s}\nSee Section~\\ref{s} \
                   and \\cite{k}.\n\\bibliographystyle{plain}\\bibliography{refs}\n\\end{document}\n";
        std::fs::write(dir.join("main.tex"), tex).unwrap();
        std::fs::write(dir.join("refs.bib"), "@article{k, author={A. Author}, title={T}, journal={J}, year={2020}}\n")
            .unwrap();
        let run = compile(&dir, "main.tex", "pdflatex").unwrap();
        assert!(run.pdf.as_ref().is_some_and(|p| p.is_file()), "{run:?}");
        assert!(run.errors.is_empty(), "{run:?}");
        if found("bibtex") {
            assert!(run.warnings.is_empty(), "references and citations resolve: {run:?}");
            assert!(run.runs >= 3, "{run:?}");
        }
        // The second time, what LaTeX left makes it shorter.
        let again = compile(&dir, "main.tex", "pdflatex").unwrap();
        assert!(again.runs == 1 && again.errors.is_empty() && again.warnings.is_empty(), "{again:?}");
        // An error is told with its line; the PDF may still be there.
        std::fs::write(dir.join("main.tex"), tex.replace("See Section", "See \\nosuchcommand Section")).unwrap();
        let wrong = compile(&dir, "main.tex", "pdflatex").unwrap();
        assert_eq!(wrong.errors.len(), 1, "{wrong:?}");
        assert!(wrong.errors[0].contains("main.tex:4: Undefined control sequence"), "{wrong:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
