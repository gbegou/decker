// Loads the TypeScript files of the words of the interface, for the programs that read them.

import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

const apps = fileURLToPath(new URL("..", import.meta.url));

/** Loads files of ui/src/words, with a server that listens to nothing. */
export async function load(...files) {
  const server = await createServer({
    root: join(apps, "write"),
    logLevel: "error",
    server: { middlewareMode: true, hmr: false, ws: false },
    optimizeDeps: { noDiscovery: true, include: [] },
  });
  try {
    return await Promise.all(files.map((file) => server.ssrLoadModule(join(apps, "ui/src/words", file))));
  } finally {
    await server.close();
  }
}
