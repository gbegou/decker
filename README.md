# decker

<img src="branding/decker_lockup.svg" alt="decker" width="420">

Four free, open source desktop programs for scientists, on Windows, Linux and macOS:

| | |
|---|---|
| **decker Write** | papers, reports and theses, typed straight onto the page you'll print |
| **decker Stage** | slides, with formulas, citations and builds |
| **decker Talk** | your talk on the projector, with your notes and a timer on your own screen |
| **decker Library** | one bibliography, one set of notations and one folder of pictures for all your papers and talks |

There's also a command line, a Python package and a server for AI assistants.

decker is still in development, and there's no release yet.

- [A closer look, and how to build it](kit/README.md)
- [User manual](docs/manual/src/index.md)
- [Developer guide](docs/dev/README.md)
- [Translate decker](docs/dev/translating.md): one text file for each language, no code to write

## What's where

| | |
|---|---|
| `kit/` | all the code: Rust crates, the apps, the Python package, the installer |
| `docs/manual/` | the user manual |
| `docs/dev/` | the developer guide |
| `docs/design/` | the design behind the code |
| `branding/` | the logo and icons |
| `conda/`, `.cargo/` | the build environment, notably for Windows without Visual Studio |

## License

MIT or Apache-2.0, whichever you prefer: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
