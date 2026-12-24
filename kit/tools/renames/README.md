# The renames of December 2026

One script for each rename of the words in the code, run in the order of their numbers from the root of
the repository:

```
for one in kit/tools/renames/0*.sh; do bash "$one"; done
cd kit && cargo fmt --all
cargo run -q -p decker-host --example wire && python3 python/tools/wire.py
```

Running one again changes nothing. A branch started before the renames is brought up to date this way:
run the scripts on it, commit, then merge. What a rename cannot decide for new code, the compiler, the
type checker of the windows, `node words/check.mjs` (in `kit/apps`) and the tests say.

| Script | Was | Is now |
|---|---|---|
| `01-work-entry.sh` | work, reference (an item of the bibliography) | entry |
| `02-colour-color.sh` | colour | color |
| `03-look.sh` | look | style; formatting, for slides brought from elsewhere; appearance, at an instant of a talk |
| `04-turn.sh` | turn, mirror, spread | rotate, flip, distribute |
| `05-master-library.sh` | master file | library |
| `06-remark-problem.sh` | remark | problem |
| `07-plan-outline.sh` | plan (of a talk) | outline |
| `08-settings-folder.sh` | config folder | settings folder |
| `09-placeholder.sh` | place (of a layout) | placeholder |

**These scripts are kept until the long-documents branch has merged, and can then be deleted**, with this
folder.
