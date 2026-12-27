# Files from anybody, December 2026

A person opens the document of a co-author, the template of a journal, a paper found on the web. What can such a file do to them? Three
questions, asked of every reader (Word, PowerPoint, LaTeX, Typst, Markdown, web pages, EMF and WMF, bibliographies, notations, `.dkw` and `.dks`), of
the LaTeX that decker starts, and of the versions a document brings with it:

1. Can it run a program, or send a file of the person somewhere?
2. Can it write or read outside of its folder?
3. Can it stop decker: no end, no memory left, a crash?

The limits that hold now are in [formats.md](../architecture/formats.md#files-from-anybody), what is read of a `.git` in
[files.md](../architecture/files.md).

## Faults found

Each has a test that failed before its correction.

### Programs run, files sent

| What a file could do | Now |
|---|---|
| **Run a program at Receive or Send.** The `.git/config` of a `.dkw` could name a `credential.helper`, which is a command line | the settings of a history that comes with a document are not used: decker reads the address, the branch and the name from them, and gives libgit2 a clean copy (`trusted.rs`). `pushurl`, `insteadOf`, `http.proxy`, `http.sslVerify`, `include.path` and the others have a test each |
| **Have the versions of another folder of the person sent** (`core.worktree`, a `.git` that is a link or names another history) | refused; the folder of a history is always that of the document |
| **Send the versions to a stranger's address, or read a folder of the computer** as a shared place | the address a document came with is shown, and used once the person agreed to it; only `https`, and a folder the person typed themselves |
| **Put a private file in the PDF of a TikZ drawing**, at an export to LaTeX. `openin_any=p` does not stop it: `\pdfobj … file`, a font of `\pdfmapline` and links of the folder go around it, and XeLaTeX reads any path it is told | pdfLaTeX only; it notes every file it opens, and a PDF made with one that is neither the document's nor LaTeX's own is thrown away (`tikz.rs`). And it runs only [once the person agreed](../architecture/formats.md#drawings-in-latex) for that document |
| **Have an import or an export copy a file of the person**: a figure named by its whole path, or a link in the folder with the name of a figure. On Windows, a path `\\server\share` also greets that server with the person's name and password | whole paths are never followed and links are followed to where they lead: into the folder, or to a figure in the two folders above (`files.rs`) |

### Decker stopped

| What | Size of the file | Now |
|---|---|---|
| A cell of a Word table that takes 4,294,967,296 columns: 100 GB asked for, the program ended. The same in tables of LaTeX, Typst and decker's own format | some letters | a table has [1,000 columns](../architecture/formats.md#files-from-anybody) and 2 million cells at most, and merged cells that are in it (`Table::settled`) |
| Content controls of Word 20,000 deep in one another: the stack full, the program ended | 1 KB compressed | a part 1,000 deep is refused, with its name |
| A LaTeX macro used in its own argument: 35 seconds and 3 GB | 300 bytes | macros give 200,000 pieces of text, and 20 more for each of the source |
| An unclosed group in such a macro: the whole source gone through again for each brace, to quote one in a message | 800 bytes | it quotes the brace |
| Bitmaps packed by runs in an EMF, 16 million pixels of 20 bytes each, as many as wanted | 15 KB | a picture with too few bytes for its size is refused, and a file has 48 million pixels |
| A damaged `.dkw` of empty files: the recovery made them all | | 2 million names, as at the opening |

## Fuzzing

`kit/fuzz/` has a program for each of the twelve readers, which `cargo fuzz` calls with files it damages, choosing the damage by the code it
reaches ([how to run it](../building.md#files-damaged-on-purpose)). For Word and PowerPoint, one part of a sound file is damaged, half of the time by
moving whole elements, which leaves XML that can be read. A file fails when its reader panics, takes 10 seconds or 2 GB, writes outside of its
folder, or makes an SVG that is not well formed, holds a script or asks for a file.

Up to three rounds of five to seven minutes for each reader, one processor each: from some ten thousand files for Word, LaTeX and PowerPoint to two
million for the notations. The first round found the table of Word and the two of LaTeX above. In the last, no reader crashed or filled the memory;
LaTeX sources with a macro in its own argument still take up to 5 seconds (10 beside other work), which is the limit on macros at work. It is a short
run: hours of it, now and then, would go deeper. The files that failed are in `kit/fuzz/seeds/`, and an ordinary test reads all of them at each push
(`decker-convert/tests/hostile.rs`).

## Looked at, and sound

- **Entities of XML** (`<!ENTITY`): the reader refuses a file that declares any. **Zip bombs**: 1 GB unpacked at most for Office, 200 times its size
  for a `.dkw`; what the archive says of its sizes is not believed.
- **Links.** Those of a document are kept as written, in exports too. decker opens only web and mail addresses, never a file or a program
  (`address.rs`). Of a page pasted from the web, only those are kept.
- **HTML shown as such**: one place in the four windows, the formatted entry of Library. Its words are escaped, and a test holds it.
- **Typst**: files of the folder only, no package is ever downloaded.
- **Which git.** libgit2 is built with `https` alone: neither of its two ways to ssh is there, so no `ssh` is started. No part of decker starts the
  program `git` on a document (it is started once, by the build, on our own source).

## Left

- **Typst code of a document can still stop decker.** A formula may hold a program: `#range(1000000000000)` takes all the memory and ends the
  program, two loops in one another take a minute. Typst cannot be stopped from outside; the way is to typeset in a program apart, which
  can be. Nothing is lost or sent (the unsaved work of other documents has its recovery copies), but such a document cannot be opened, and
  closes the others with it. On the [roadmap](../roadmap.md).
- **A folder with links.** The pages show a picture that is a link to a file elsewhere, as they must for those who keep figures so; the exports copy
  only what is said above. A PDF therefore holds what the pages show.
- **The windows have no content security policy** (`csp` in `tauri.conf.json`). It would be a second wall behind the escaped words; it needs a run on
  the three systems.
- **The credential helpers of the computer's own settings** are started by libgit2 in the folder decker was started from. Started from a terminal in
  a hostile folder, `git` there would read its settings. Opening a document does not change that folder.
- **MiKTeX**: the checks of TikZ were made with TeX Live. Where the notes of what was read are missing, there is no PDF; whether MiKTeX's own
  installer of packages stays quiet was not seen.
