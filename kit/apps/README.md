# The front ends of the decker apps

One npm workspace:

- `ui/`: what the apps share (Svelte and TypeScript): the pages, the toolbar, the panels,
  the commands, the words. Start with `ui/src/backend/backend.ts`, then
  `ui/src/document/open.svelte.ts`.
- `write/`: decker Write. `write/src/` is its window, `write/src-tauri/` its Rust side,
  `write/e2e/` its end-to-end tests.

How to run, test and build them: [`docs/dev/building.md`](../../docs/dev/building.md).
How they are made: [`docs/dev/architecture.md`](../../docs/dev/architecture.md), "The apps".
