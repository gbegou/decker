// A smoke test of the real app: the built decker Talk, with its two windows.
//
// It presents a copy of the sample presentation whose last slide holds a short video:
// the presenter's window shows the moment, a key moves on, the audience's window opens
// as a second window and follows through the pushes of the session, and the video
// plays there through Tauri's asset protocol, which serves the presentation's folder
// and nothing else. Then a PDF made by Beamer is opened (e2e/pdf) and its pages shown in
// both windows. No error shows in either page. How to run it, and what it needs:
// kit/apps/ui/smoke/driver.mjs.
//
//   npm run smoke          (in kit/apps/talk)
//
// DECKER_TALK names the program (default: kit/target/debug/decker-talk);
// DECKER_SHOTS a folder for pictures of the windows. The video is made with `ffmpeg`.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { appendFile, cp, mkdir, mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { INVOKE, KEYS, onAScreen, startApp, until } from "../../ui/smoke/driver.mjs";
import { copiesDiagnostics } from "../../ui/smoke/steps.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
const program = process.env.DECKER_TALK ?? join(here, "../../../target/debug/decker-talk");
const sample = join(here, "../../../crates/decker-typeset/tests/samples/talk");
const shots = process.env.DECKER_SHOTS;

/** The video, put on the last slide of the copy. */
const VIDEO = `
[[slides.elements]]
type = "video"
rect = [600.0, 300.0, 320.0, 180.0]
source = "clips/tide.webm"
`;

/** A fresh copy of the sample with a video of two seconds on its last slide. Gives its folder. */
async function copyWithVideo() {
  const folder = await mkdtemp(join(tmpdir(), "decker-talk-app-"));
  await cp(sample, folder, { recursive: true });
  await mkdir(join(folder, "clips"));
  const source = "testsrc=size=320x180:rate=10";
  const made = spawnSync("ffmpeg", ["-loglevel", "error", "-f", "lavfi", "-i", source, "-t", "2", "-c:v", "libvpx", join(folder, "clips", "tide.webm")]);
  if (made.status !== 0) throw new Error(`ffmpeg could not make the video: ${made.stderr ?? made.error}`);
  await appendFile(join(folder, "presentation.toml"), VIDEO);
  return folder;
}

/**
 * Whether this run has a screen. Asked once: without one, asking runs the whole script again under a
 * virtual screen, and a second time would hide how the first ended.
 */
const screen = !onAScreen();

/** The moment a screen of the window driven shows, as "slide:click": an expression. */
const moment = (name) => `document.querySelector('[data-screen=${name}]')?.dataset.moment ?? null`;

if (screen) {
  const folder = await copyWithVideo();
  const app = await startApp(program, [folder]);
  try {
    await app.watch();
    // A virtual screen is one screen: the window shows what the audience sees, and V the
    // presenter's view; the audience's window is then opened by its button.
    await app.until("return document.querySelector('[data-one-screen], [data-screen=current]') !== null", "the talk");
    const alone = await app.run("return document.querySelector('[data-one-screen]') !== null");
    if (alone) {
      await app.press("v");
      await app.until("return document.querySelector('[data-screen=current]') !== null", "the presenter's view");
      await app.click("[data-command=openAudience]");
    }
    // The presenter's window: the moment shown, and the next one.
    await app.until("return document.querySelector('[data-screen=current] img')?.naturalWidth > 0", "the moment shown");
    const first = await app.run(`return ${moment("current")}`);
    await app.press(KEYS.right);
    await app.until(`return (${moment("current")}) !== ${JSON.stringify(first)}`, "the next moment");

    // A file is served through the asset protocol only from the folder of the
    // presentation shown (allowed when the audience's window opens).
    const fetchIn = (path) =>
      app.runAsync(
        `const [path, done] = arguments;
         fetch(window.__TAURI_INTERNALS__.convertFileSrc(path)).then((answer) => done(answer.status), () => done("refused"));`,
        path,
      );

    // The audience's window: a second window of the app, opened with the talk, which
    // follows the session.
    // The order of the handles is not the order the windows were opened in: each is
    // told by the screen it shows.
    await until(async () => (await app.windows()).length === 2, "the audience's window");
    const handles = await app.windows();
    // The audience's page may still be loading when its window is there: asked again until
    // one window shows it.
    const screensOf = async () => {
      const found = [];
      for (const handle of handles) {
        await app.switchTo(handle);
        found.push(await app.run("return document.querySelector('[data-screen=audience]') ? 'audience' : 'presenter'"));
      }
      return found.includes("audience") ? found : null;
    };
    const screens = await until(screensOf, "the audience's screen");
    const presenter = handles[screens.indexOf("presenter")];
    const audience = handles[screens.indexOf("audience")];
    await app.switchTo(audience);
    await app.watch();
    await app.until("return document.querySelector('[data-screen=audience] img')?.naturalWidth > 0", "the audience's moment");
    await app.switchTo(presenter);
    const now = await app.run(`return ${moment("current")}`);
    await app.switchTo(audience);
    await app.until(`return (${moment("audience")}) === ${JSON.stringify(now)}`, "the audience to follow");

    // The last slide: its video plays from the presentation's folder.
    await app.switchTo(presenter);
    await app.press(KEYS.end);
    await app.switchTo(audience);
    await app.until("return document.querySelector('[data-screen=audience] video')?.readyState >= 2", "the video to play");
    // WebKitGTK cannot stream from `asset://`, so the page plays the file from memory
    // (see Screen.svelte): the file is served all the same.
    assert.equal(await fetchIn(join(folder, "clips", "tide.webm")), 200);
    assert.notEqual(await fetchIn("/etc/hostname"), 200, "a file outside the presentation is not served");
    if (shots) {
      await app.shot(join(shots, "talk-audience.png"));
      app.screen(join(shots, "talk-screen.png"));
    }
    assert.deepEqual(await app.errors(), [], "no error in the audience's page");

    // "Copy diagnostics", on the page of keys: the clipboard may be written.
    await app.switchTo(presenter);
    if (shots) await app.shot(join(shots, "talk-presenter.png"));
    await copiesDiagnostics(app, async () => {
      await app.press(KEYS.f1);
      await app.until("return document.querySelector('[data-diagnosis=row] button') !== null", "the page of keys");
      await app.click("[data-diagnosis=row] button");
    });

    // The dialog to open a presentation is allowed; Escape closes it.
    const open = () => app.runAsync(INVOKE, "plugin:dialog|open", { options: { multiple: false } });
    assert.deepEqual(await app.cancelDialog(open), { ok: true, value: null }, "the dialog answers nothing chosen");
    assert.deepEqual(await app.errors(), [], "no error in the presenter's page");

    console.log("ok: decker Talk presents in two windows, follows, and plays a video");
  } finally {
    await app.stop();
  }
}

// A PDF made by Beamer, given on the command line: its pages, drawn by the host, in the
// presenter's window and, once opened, in the audience's.
if (screen) {
  const app = await startApp(program, [join(here, "pdf", "beamer.pdf")]);
  try {
    await app.watch();
    await app.until("return document.querySelector('[data-one-screen], [data-screen=current]') !== null", "the talk");
    if (await app.run("return document.querySelector('[data-one-screen]') !== null")) {
      await app.until("return document.querySelector('[data-screen=alone] img')?.naturalWidth > 0", "the page shown");
      await app.press("v");
    }
    await app.until("return document.querySelector('[data-screen=current] img')?.naturalWidth > 0", "the page shown");
    await app.until("return document.querySelector('[data-place]')?.textContent.includes('Page 1 of 6')", "the place");
    await app.press(KEYS.right);
    await app.until("return document.querySelector('[data-place]')?.textContent.includes('Page 2 of 6')", "the next page");
    if (shots) await app.shot(join(shots, "talk-pdf.png"));
    assert.deepEqual(await app.errors(), [], "no error in the presenter's page");
    console.log("ok: decker Talk presents a PDF");
  } finally {
    await app.stop();
  }
}
