// What the browser tests of decker Library share: they start `decker serve` and the built pages
// of decker Library and decker Write, and give each test a library of its own.
//
// The tests drive the real thing, from a key press in the browser to the file on disk; only the
// Tauri windows are replaced by pages. Nothing leaves the machine: DOIs are looked up at a
// registry made here (`DECKER_DOI_REGISTRY`).
//
// Run them with `npm run e2e` in kit/apps/library (after `cargo build -p decker`). For
// DECKER and DECKER_CHROMIUM see decker Write's harness.

import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { createInterface } from "node:readline";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { buildPage, freePort, launch, servePage } from "../../ui/e2e/page.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
const app = join(here, "..");
const decker = process.env.DECKER ?? join(app, "../../target/debug/decker");

/** A registry of DOIs that knows a few made-up ones. Gives its address and what it was asked. */
async function registry(records) {
  const asked = [];
  const server = createServer((request, response) => {
    asked.push({ path: decodeURIComponent(request.url ?? ""), agent: request.headers["user-agent"] ?? "" });
    const record = records[decodeURIComponent(request.url ?? "").slice(1)];
    response.writeHead(record ? 200 : 404, { "Content-Type": "application/vnd.citationstyles.csl+json" });
    response.end(record ? JSON.stringify(record) : "");
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  return { address: `http://127.0.0.1:${server.address().port}/`, asked, stop: () => new Promise((resolve) => server.close(resolve)) };
}

/** Starts everything. Returns what the tests need, and `stop` to end it all. */
export async function start({ records = {} } = {}) {
  const port = await freePort();
  const settings = await mkdtemp(join(tmpdir(), "decker-e2e-config-"));
  const dois = await registry(records);
  const serve = spawn(decker, ["serve", "--port", String(port)], {
    stdio: ["ignore", "pipe", "inherit"],
    env: { ...process.env, DECKER_SETTINGS_FOLDER: settings, DECKER_DOI_REGISTRY: dois.address },
  });
  await new Promise((resolve, reject) => {
    serve.stdout.once("data", resolve);
    serve.once("error", () => reject(new Error(`cannot run ${decker}: build it with cargo build -p decker`)));
  });
  const site = await servePage(app);
  const browser = await launch();
  /** The page of decker Write, built when a test asks for it. */
  let write = null;

  /** A page, in which an error fails the test that caused it. `prepare` makes it ready before it loads. */
  const page = async (address, { prepare, ...options } = {}) => {
    const made = await browser.newPage({ viewport: { width: 1180, height: 760 }, permissions: ["clipboard-read", "clipboard-write"], ...options });
    made.on("pageerror", (error) => {
      throw error;
    });
    await prepare?.(made);
    await made.goto(address);
    return made;
  };

  return {
    /** What the registry was asked, in order. */
    asked: dois.asked,
    settings,
    /** Opens a page of decker Library with these words after the address. */
    page: (query = "", options = {}) => page(`${site.address}?serve=${port}&addresses=keep${query}`, options),
    /** A library with this text, open in a page; `files` are put beside it. */
    async open(text, { kind = "Bibliography", files = {}, ...options } = {}) {
      const folder = await mkdtemp(join(tmpdir(), "decker-e2e-"));
      const file = join(folder, { Bibliography: "library.bib", Notations: "notations.toml", Pictures: "pictures.toml" }[kind]);
      await writeFile(file, text);
      for (const [name, content] of Object.entries(files)) await writeFile(join(folder, name), content);
      const made = await this.page(`&kind=${kind}&path=${encodeURIComponent(file)}`, options);
      await made.getByRole("heading", { level: 1 }).waitFor();
      return { page: made, file, folder };
    },
    /** A document open in decker Write, on the same host; `inside` names a folder of its own for it. */
    async document(text, others = {}, inside = "") {
      if (!write) {
        const built = await buildPage(join(app, "../write"));
        const kept = process.env.DECKER_PAGE;
        process.env.DECKER_PAGE = built;
        write = { built, site: await servePage(join(app, "../write")) };
        if (kept === undefined) delete process.env.DECKER_PAGE;
        else process.env.DECKER_PAGE = kept;
      }
      const folder = join(await mkdtemp(join(tmpdir(), "decker-e2e-paper-")), inside);
      await mkdir(folder, { recursive: true });
      await writeFile(join(folder, "document.md"), text);
      for (const [name, content] of Object.entries(others)) await writeFile(join(folder, name), content);
      const made = await page(`${write.site.address}?serve=${port}&addresses=keep&open=${encodeURIComponent(folder)}`, { viewport: { width: 1300, height: 900 } });
      await made.waitForSelector(".sheet img");
      return { page: made, folder };
    },
    /** An assistant's program on the person's library: `ask(tool, arguments)` gives what it is answered. */
    assistant() {
      const program = spawn(decker, ["mcp"], { stdio: ["pipe", "pipe", "inherit"], env: { ...process.env, DECKER_SETTINGS_FOLDER: settings } });
      const lines = createInterface({ input: program.stdout })[Symbol.asyncIterator]();
      let last = 0;
      const send = async (method, params) => {
        last += 1;
        program.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", id: last, method, params })}\n`);
        for (;;) {
          const { value } = await lines.next();
          const message = JSON.parse(value);
          if (message.id === last) return message.result;
        }
      };
      const ready = send("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "Stub", version: "1" } });
      return {
        async ask(tool, given) {
          await ready;
          const result = await send("tools/call", { name: tool, arguments: given });
          return result.content.map((part) => part.text ?? "").join("\n");
        },
        stop: () => program.kill(),
      };
    },
    async stop() {
      await browser.close();
      await site.stop();
      if (write) {
        await write.site.stop();
        await rm(write.built, { recursive: true, force: true });
      }
      serve.kill();
      await dois.stop();
      await rm(settings, { recursive: true, force: true });
    },
  };
}

export { until } from "../../write/e2e/harness.mjs";
