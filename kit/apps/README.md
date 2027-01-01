# The front ends of the decker apps

One npm workspace:

- `ui/`: what the apps share (Svelte and TypeScript): the pages, the slides, the toolbar, the panels, the
  commands, the words. Start with `ui/src/backend/backend.ts`, then `ui/src/document/open.svelte.ts`.
- `write/`, `stage/`, `talk/`, `library/`: the apps. In each, `src/` is its window, `e2e/` its end-to-end tests.
  Their Rust side is one program, `kit/crates/decker`.
- `tauri.mjs`: `npm run tauri dev`, in the folder of an app, runs it while you work on it.
- `manual/`: takes the pictures of the manual and writes its page of keys ([README](manual/README.md)).
- `looks/`: a walk through Write, Stage and Talk that takes a picture of every step, to judge how they look
  ([the design system](../../docs/dev/design-system.md)).
- `trial/`: the windows for a tester who has only a shell ([trials](../../docs/dev/trials.md)).

How to run, test and build them: [building](../../docs/dev/building.md).
How they are made: [the apps](../../docs/dev/architecture/apps.md) and [from a key to a page](../../docs/dev/architecture/typing.md).
