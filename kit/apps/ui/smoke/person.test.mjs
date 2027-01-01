// The clipboard of the smoke tests, with a slow `xclip` in the place of the real one.

import assert from "node:assert/strict";
import { chmod, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { clipboardAs, giveClipboard } from "./person.mjs";

/** Gives what it holds (`-o`), or takes what it reads: half a second after it ended, as on a busy computer. */
const SLOW = `#!/bin/sh
held="$(dirname "$0")/held"
case "$*" in
  *-o) cat "$held" ;;
  *) cat > "$held.new"; (sleep 0.5; mv "$held.new" "$held") > /dev/null 2>&1 & ;;
esac
`;

test("what is put on the clipboard is there when it is said to be", { skip: process.platform === "win32" }, async () => {
  const folder = await mkdtemp(join(tmpdir(), "decker-xclip-"));
  const path = process.env.PATH;
  try {
    await writeFile(join(folder, "xclip"), SLOW);
    await chmod(join(folder, "xclip"), 0o755);
    process.env.PATH = `${folder}:${path}`;
    await giveClipboard("before");
    await giveClipboard("<p>after</p>", "text/html");
    assert.equal(clipboardAs("text/html").toString(), "<p>after</p>");
  } finally {
    process.env.PATH = path;
    await rm(folder, { recursive: true });
  }
});
