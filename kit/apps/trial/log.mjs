// The record of a trial: every action with the window before and after it, and what the tester
// noted, in a page that a person can open at any time (`index.html` in the folder of the trial).

import { createHash } from "node:crypto";
import { appendFile, writeFile } from "node:fs/promises";
import { join } from "node:path";

/** The page: it reads the steps from `log.js`, which grows as the trial goes. */
const PAGE = `<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <title>A trial of decker</title>
    <style>
      body { margin: 0; display: grid; grid-template-columns: 340px 1fr; height: 100vh; font: 14px/1.4 system-ui, sans-serif; color: #1c2230; }
      nav { overflow: auto; border-right: 1px solid #cbd0da; background: #f5f6f9; }
      nav button { display: block; width: 100%; padding: 6px 12px; border: 0; border-bottom: 1px solid #e3e6ec; background: none; font: inherit; text-align: left; overflow-wrap: anywhere; cursor: pointer; }
      nav button.now { background: #d9e4fd; }
      nav .fault { border-left: 5px solid #b3261e; }
      nav .note { border-left: 5px solid #8a5a00; }
      nav .failed { color: #b3261e; }
      nav small { color: #5b6375; }
      main { overflow: auto; padding: 12px 20px; }
      pre { white-space: pre-wrap; font: inherit; background: #f5f6f9; padding: 8px 12px; }
      .pair { display: grid; grid-template-columns: repeat(auto-fit, minmax(420px, 1fr)); gap: 16px; }
      figure { margin: 0; }
      .view { position: relative; }
      .view img { width: 100%; border: 1px solid #cbd0da; display: block; }
      .view i { position: absolute; width: 22px; height: 22px; margin: -13px; border: 3px solid #d81b60; border-radius: 50%; }
    </style>
  </head>
  <body>
    <nav></nav>
    <main></main>
    <script>
      const steps = [];
      const step = (one) => steps.push(one);
    </script>
    <script src="log.js"></script>
    <script>
      const [nav, main] = [document.querySelector("nav"), document.querySelector("main")];
      let now = 0;
      const put = (parent, tag, text = "", kind = "") => {
        const made = document.createElement(tag);
        made.textContent = text;
        made.className = kind;
        parent.append(made);
        return made;
      };
      const view = (parent, title, picture, marks) => {
        if (!picture) return;
        const figure = put(parent, "figure");
        put(figure, "figcaption", title);
        const box = put(figure, "div", "", "view");
        const image = put(box, "img");
        image.onload = () => {
          for (const [x, y] of marks) {
            const mark = put(box, "i");
            mark.style.left = (100 * x) / image.naturalWidth + "%";
            mark.style.top = (100 * y) / image.naturalHeight + "%";
          }
        };
        image.src = "pictures/" + picture;
      };
      const show = (at) => {
        now = Math.max(0, Math.min(steps.length - 1, at));
        const one = steps[now];
        [...nav.children].forEach((button, place) => button.classList.toggle("now", place === now));
        nav.children[now]?.scrollIntoView({ block: "nearest" });
        main.replaceChildren();
        if (!one) return void put(main, "p", "Nothing was done yet.");
        put(main, "h1", one.number + ". " + one.did);
        put(main, "p", [one.at, one.person, one.window].filter(Boolean).join(" · "));
        if (one.said) put(main, "pre", one.said);
        if (one.unseen?.length) put(main, "pre", "Not shown to the tester: " + one.unseen.join("\\n"));
        const pair = put(main, "div", "", "pair");
        view(pair, "Before", one.before, one.marks ?? []);
        view(pair, "After", one.after, []);
      };
      steps.forEach((one, at) => {
        const button = put(nav, "button", one.number + ". " + one.did, one.kind + (one.done ? "" : " failed"));
        put(button, "br");
        put(button, "small", [one.person, one.window].filter(Boolean).join(" · "));
        button.onclick = () => show(at);
      });
      onkeydown = (event) => {
        const by = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[event.key];
        if (by) { event.preventDefault(); show(now + by); }
      };
      show(Math.max(0, steps.findIndex((one) => location.hash === "#" + one.number)));
    </script>
  </body>
</html>
`;

/** Starts the record in the folder of a trial. */
export async function startLog(folder) {
  await writeFile(join(folder, "index.html"), PAGE);
  await writeFile(join(folder, "log.js"), "");
  let number = 0;
  let pictures = 0;
  /** The name of each picture kept, by what it holds: a window that did not change is kept once. */
  const kept = new Map();
  return {
    /** Keeps a picture and gives its name in `pictures/`. */
    async picture(png, window) {
      const hash = createHash("sha256").update(png).digest("hex");
      if (!kept.has(hash)) {
        const name = `${String(++pictures).padStart(4, "0")}-${window}.png`;
        await writeFile(join(folder, "pictures", name), png);
        kept.set(hash, name);
      }
      return kept.get(hash);
    },
    /** Keeps a step: what was done, by whom, where, and what came of it. */
    async step(one) {
      const at = new Date().toTimeString().slice(0, 8);
      // A "</script>" in what was typed would end the script.
      await appendFile(join(folder, "log.js"), `step(${JSON.stringify({ number: ++number, at, ...one }).replaceAll("<", "\\u003c")});\n`);
      return number;
    },
  };
}
