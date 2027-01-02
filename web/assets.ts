// Versioned asset URLs: build.sh injects a content hash per file (ASSET_V), so /assets/* can be cached as immutable
// and a deploy only re-downloads the files that changed.
declare const ASSET_V: Record<string, string>;
const V: Record<string, string> = typeof ASSET_V === "undefined" ? {} : ASSET_V;
/** "assets/sfx/bark.ogg" → "assets/sfx/bark.ogg?v=1a2b3c4d" (a leading "./" is fine). */
export const av = (path: string) => {
  const k = path.replace(/^\.\//, "");
  return V[k] ? `${path}?v=${V[k]}` : path;
};
