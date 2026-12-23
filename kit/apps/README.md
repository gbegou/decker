# The front ends of the decker apps

One npm workspace:

- `ui/`: what the apps share (Svelte and TypeScript): the pages, the slides, the toolbar, the panels, the
  commands, the words. Start with `ui/src/backend/backend.ts`, then `ui/src/document/open.svelte.ts`.
- `write/`, `stage/`, `talk/`: decker Write, Stage and Talk. In each, `src/` is its window, `src-tauri/`
  its Rust side, `e2e/` its end-to-end tests.
- `manual/`: takes the pictures of the manual and writes its page of keys ([README](manual/README.md)).
- `looks/`: a walk through the three apps that takes a picture of every step, to judge how they look
  ([the design system](../../docs/dev/design-system.md)).

How to run, test and build them: [building](../../docs/dev/building.md).
How they are made: [the apps](../../docs/dev/architecture/apps.md) and [from a key to a page](../../docs/dev/architecture/typing.md).
