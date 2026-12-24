#!/usr/bin/env bash
# Calls the folder of a person's settings, words, logs and macros the *settings folder* in the code
# too, not the "config folder": `decker_spell::settings_folder`, the environment variable
# `DECKER_SETTINGS_FOLDER`.
#
# Run it from the root of the repository: `bash kit/tools/renames/08-settings-folder.sh`. Running
# it again changes nothing.
set -euo pipefail
[ -d kit/crates ] || { echo "Run this from the root of the repository." >&2; exit 1; }

git ls-files --cached --others --exclude-standard -- kit docs .github |
  grep -E '\.(rs|ts|svelte|mjs|py|md|toml|sh|yml|ps1)$' |
  grep -vE '/wire/|/_wire/|/packages/preview/|docs/dev/(history\.md|wording\.md|glossary\.md|parity\.md|audits/)|docs/design/|kit/tools/' |
  while read -r file; do if [ -f "$file" ]; then echo "$file"; fi; done |
  { xargs grep -liE 'config[_ ]?folder' || true; } |
  xargs -r perl -0777 -i -pe '
    # Half of what `use_config_folder` does had the name it takes here.
    s/\buse_settings_folder\b/use_library_settings/g;
    s/\bDECKER_CONFIG_FOLDER\b/DECKER_SETTINGS_FOLDER/g;
    s/\bconfig_folder\b/settings_folder/g;
    s/_config_folder\b/_settings_folder/g;
    s/\bconfigFolder\b/settingsFolder/g;
    s/\bconfig folder\b/settings folder/g;
  '

echo "Now, in kit/: cargo fmt --all && cargo run -q -p decker-host --example wire && python3 python/tools/wire.py"
