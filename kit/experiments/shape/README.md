# Experiments: one program for every app

Small stand-ins for decker that answer, on real Windows and Mac computers of the CI
(`.github/workflows/shape.yml`), what cannot be settled by reading. **Temporary**: this folder and its
workflow go once the one program is in place, and what they showed goes in `docs/dev/installer.md`.

- `windows/`: a windowless program (`deckerw.exe`) reached from a terminal through a tiny one
  (`decker.exe`); a Start-menu entry with an identity of its own; the list "Open with" when several
  apps are one program. `check.ps1` says what it finds.
- `macos/`: several `.app` bundles, each with a tiny program, that load one shared library.
  `check.sh` says what it finds.
