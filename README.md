# decker

<img src="branding/decker_lockup.svg" alt="decker" width="420">

Four desktop programs for scientists, free and open source, for Windows, Linux and macOS:

| | |
|---|---|
| **decker Write** | papers, reports and theses, typed on the page as it will be printed |
| **decker Stage** | slides, with formulas, citations and builds |
| **decker Talk** | presenting: the slides on the projector, the notes and the time in front of you |
| **decker Library** | the bibliography and the notations that your papers and talks share |

with a command line, a Python package and a server for AI assistants.

Status: in development, no release yet.

- [What it is and how to build it](kit/README.md)
- [User manual](docs/manual/src/index.md)
- [Developer guide](docs/dev/README.md)

## Layout of the repository

| | |
|---|---|
| `kit/` | all the code: Rust crates, the apps, the Python package, the installer |
| `docs/manual/` | the user manual |
| `docs/dev/` | the developer guide |
| `docs/design/` | the design the code follows |
| `branding/` | the logo and icons |
| `conda/`, `.cargo/` | the build environment, notably for Windows without Visual Studio |

## License

MIT or Apache-2.0, at your choice: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
