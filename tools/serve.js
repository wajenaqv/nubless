// Serves this folder's mocks on localhost so they can be opened in a browser:
//   bun tools/serve.js   ->   http://localhost:5330/docs/ideas/app-mockup.html
import { join, normalize } from "node:path";

const root = join(import.meta.dir, "..");
const port = Number(process.env.PORT || 5330);

Bun.serve({
  port,
  hostname: "127.0.0.1",
  async fetch(request) {
    const path = normalize(decodeURIComponent(new URL(request.url).pathname));
    // only files under docs/, and never outside this folder
    if (!path.replaceAll("\\", "/").startsWith("/docs/") || path.includes("..")) {
      return new Response("not found", { status: 404 });
    }
    const file = Bun.file(join(root, path));
    if (!(await file.exists())) return new Response("not found", { status: 404 });
    return new Response(file, { headers: { "cache-control": "no-store" } });
  },
});
console.log(`mocks on http://localhost:${port}/docs/ideas/app-mockup.html`);
