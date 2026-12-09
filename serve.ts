// Dev server: static dist/ with the cross-origin isolation headers the doc's _headers file sets on Cloudflare.
import { normalize, join } from "node:path";
const root = join(import.meta.dir, "dist");
const headers = {
  "Cross-Origin-Opener-Policy": "same-origin",
  "Cross-Origin-Embedder-Policy": "require-corp",
  "Cross-Origin-Resource-Policy": "same-origin",
  "Cache-Control": "no-cache",
};
const server = Bun.serve({
  port: Number(process.env.PORT ?? 8080),
  async fetch(req) {
    let p = decodeURIComponent(new URL(req.url).pathname);
    if (p.endsWith("/")) p += "index.html";
    const file = normalize(join(root, p));
    if (!file.startsWith(root)) return new Response("forbidden", { status: 403 });
    const f = Bun.file(file);
    return (await f.exists()) ? new Response(f, { headers }) : new Response("not found", { status: 404, headers });
  },
});
console.log(`Homestead on http://localhost:${server.port}`);
