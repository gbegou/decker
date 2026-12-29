// What the page of an app may load and run (its content security policy), for the pages that `vite preview` serves: those
// of the browser tests, of the manual's pictures, of the walks through the looks. It is the policy of the program itself
// (`security.csp` in kit/crates/decker/tauri.conf.json), so that what it would refuse in the window fails here.
//
// `npm run dev` has none: Vite puts scripts in the page to change it while you type.

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** The settings of the program. */
const SETTINGS = fileURLToPath(new URL("../crates/decker/tauri.conf.json", import.meta.url));

/** What the tests need besides: `decker serve`, behind the page instead of Tauri, and reading a picture that shows. */
const FOR_TESTS = {
  "connect-src": "ws://127.0.0.1:* http://127.0.0.1:* blob:",
  // The videos of a talk, which come from `decker serve` too, and the pictures before them.
  "img-src": "http://127.0.0.1:*",
  "media-src": "http://127.0.0.1:*",
};

/** The headers of the pages `vite preview` serves. */
export function headers() {
  const { csp } = JSON.parse(readFileSync(SETTINGS, "utf8")).app.security;
  const said = Object.entries(csp).map(([kind, sources]) => [kind, sources, FOR_TESTS[kind] ?? ""].join(" ").trim());
  return { "Content-Security-Policy": said.join("; ") };
}
