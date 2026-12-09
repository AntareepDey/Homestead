// Save files (OPFS): 4-byte header length, JSON header, gzip(postcard body). Shared by the UI and the game worker.
export const CURRENT = "game.homestead";
export const isCheckpoint = (n: string) => n.startsWith("cp-") && n.endsWith(".homestead");

export const opfs = () => navigator.storage.getDirectory();
export async function gz(b: Uint8Array, mode: "c" | "d") {
  const s = new Blob([b as BlobPart]).stream().pipeThrough(mode === "c" ? new CompressionStream("gzip") : new DecompressionStream("gzip"));
  return new Uint8Array(await new Response(s).arrayBuffer());
}
export function pack(header: object, body: Uint8Array) {
  const h = new TextEncoder().encode(JSON.stringify(header));
  const out = new Uint8Array(4 + h.length + body.length);
  new DataView(out.buffer).setUint32(0, h.length, true);
  out.set(h, 4);
  out.set(body, 4 + h.length);
  return out;
}
export function unpack(f: Uint8Array) {
  const n = new DataView(f.buffer, f.byteOffset).getUint32(0, true);
  if (n > f.length - 4) throw new Error("not a save");
  return { header: JSON.parse(new TextDecoder().decode(f.subarray(4, 4 + n))), body: f.subarray(4 + n) };
}
export async function readFile(name: string) {
  try {
    const h = await (await opfs()).getFileHandle(name);
    return new Uint8Array(await (await h.getFile()).arrayBuffer());
  } catch {
    return null;
  }
}
export async function writeFile(name: string, data: Uint8Array) {
  const h = await (await opfs()).getFileHandle(name, { create: true });
  const w = await (h as any).createWritable();
  await w.write(data);
  await w.close();
}
export async function removeFile(name: string) {
  await (await opfs()).removeEntry(name).catch(() => {});
}
export async function listCheckpoints() {
  const out: { name: string; header: any }[] = [];
  for await (const name of (await opfs() as any).keys()) {
    if (!isCheckpoint(name)) continue;
    const f = await readFile(name);
    try {
      if (f) out.push({ name, header: unpack(f).header });
    } catch {}
  }
  return out.sort((a, b) => (b.header.saved ?? 0) - (a.header.saved ?? 0));
}
