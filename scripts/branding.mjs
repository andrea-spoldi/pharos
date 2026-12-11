// Branding folder checks for branded builds (T-013). Pure helpers; the CLI is build-branded.mjs.
import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

export const PLAIN_IDENTIFIER = "io.pharos.desktop";
const ICONS = ["32x32.png", "128x128.png", "128x128@2x.png", "icon.icns", "icon.png"];

/** Checks `dir` holds platform.json, icon.png and a tauri.conf.json overlay; throws naming what is wrong. */
export function checkBrandingDir(dir) {
  const root = resolve(dir);
  const platformPath = join(root, "platform.json");
  const iconPath = join(root, "icon.png");
  const overlayPath = join(root, "tauri.conf.json");
  for (const path of [platformPath, iconPath, overlayPath]) {
    if (!existsSync(path)) throw new Error(`${path} is missing`);
  }
  let overlay;
  try {
    overlay = JSON.parse(readFileSync(overlayPath, "utf8"));
  } catch (e) {
    throw new Error(`${overlayPath} is not valid JSON: ${e.message}`);
  }
  const required = {
    identifier: overlay.identifier,
    productName: overlay.productName,
    "app.windows[0].title": overlay.app?.windows?.[0]?.title,
  };
  for (const [key, value] of Object.entries(required)) {
    if (typeof value !== "string" || !value.trim()) throw new Error(`${overlayPath} must set ${key}`);
  }
  const unexpected = disallowedKeys(overlay);
  if (unexpected.length) {
    throw new Error(`${overlayPath} may only set productName, identifier, version and app.windows[].title; found ${unexpected.join(", ")}`);
  }
  // Case-insensitive: macOS paths are, so IO.Pharos.Desktop would share plain Pharos's data folder.
  if (overlay.identifier.toLowerCase() === PLAIN_IDENTIFIER) {
    throw new Error(`${overlayPath}: identifier must differ from ${PLAIN_IDENTIFIER}, or the build shares plain Pharos's data and secrets`);
  }
  return { platformPath, overlay, iconPath };
}

/** Keys outside the allow-list: a brand must not loosen the CSP or run its own build commands. */
function disallowedKeys(overlay) {
  const out = Object.keys(overlay)
    .filter((k) => !["productName", "identifier", "version", "app"].includes(k));
  if (overlay.app && typeof overlay.app === "object") {
    out.push(...Object.keys(overlay.app).filter((k) => k !== "windows").map((k) => `app.${k}`));
    (Array.isArray(overlay.app.windows) ? overlay.app.windows : []).forEach((w, i) =>
      out.push(...Object.keys(w ?? {}).filter((k) => k !== "title").map((k) => `app.windows[${i}].${k}`)),
    );
  }
  return out;
}

/**
 * The config passed to `tauri --config`. Tauri merges it as a JSON merge patch, which replaces
 * arrays whole, so the window list is rebuilt from `base` with the overlay's fields on top.
 */
export function brandedOverlay(overlay, iconDir, base) {
  const baseWindows = base.app?.windows ?? [];
  const windows = (overlay.app?.windows ?? []).map((w, i) => ({ ...baseWindows[i], ...w }));
  return {
    ...overlay,
    app: { ...overlay.app, windows: [...windows, ...baseWindows.slice(windows.length)] },
    bundle: { ...overlay.bundle, icon: ICONS.map((name) => join(iconDir, name)) },
  };
}
