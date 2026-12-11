#!/usr/bin/env node
// npm run build:branded -- <branding-dir>   (or dev:branded for `tauri dev`)
// Builds Pharos with a team's name, icon, app id and built-in platform repo (T-013).
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { brandedOverlay, checkBrandingDir } from "./branding.mjs";

const args = process.argv.slice(2);
const dev = args.includes("--dev");
const dir = args.find((a) => !a.startsWith("--"));
if (!dir) {
  console.error("usage: npm run build:branded -- <branding-dir>  |  npm run dev:branded -- <branding-dir>");
  process.exit(2);
}

let checked;
try {
  checked = checkBrandingDir(dir);
} catch (e) {
  console.error(`branding: ${e.message}`);
  process.exit(1);
}
const { platformPath, overlay, iconPath } = checked;

const root = resolve(import.meta.dirname, "..");
const run = (cmd, cmdArgs, env = process.env) => {
  const r = spawnSync(cmd, cmdArgs, { cwd: root, stdio: "inherit", env });
  if (r.status !== 0) process.exit(r.status ?? 1);
};

const work = mkdtempSync(join(tmpdir(), "pharos-branded-"));
const iconDir = join(work, "icons");
run("npx", ["tauri", "icon", iconPath, "-o", iconDir]);

const base = JSON.parse(readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8"));
const overlayPath = join(work, "overlay.json");
writeFileSync(overlayPath, JSON.stringify(brandedOverlay(overlay, iconDir, base), null, 2));

console.log(`branding: ${overlay.productName} (${overlay.identifier}) with ${platformPath}`);
run("npx", ["tauri", dev ? "dev" : "build", "--config", overlayPath], {
  ...process.env,
  PHAROS_PLATFORM_CONFIG: platformPath,
});
