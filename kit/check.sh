#!/bin/bash
# Checks the Kit the way CI does. Run it before every commit: `kit/check.sh`.
#
# The checks themselves are in check.mjs, a Node script, so that Windows runs exactly the
# same ones without a Unix shell (`node kit\check.mjs` in an Anaconda Prompt). This file
# only starts it. Its last line is "All green" only when everything passed.
exec node "$(dirname "$0")/check.mjs" "$@"
