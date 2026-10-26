import { copyFileSync, mkdirSync, readdirSync } from "node:fs";
import { basename, join, resolve } from "node:path";

const [target, platform] = process.argv.slice(2);
if (!target || !platform || !/^[a-z0-9_-]+$/.test(target)) {
  throw new Error(
    "Usage: node scripts/collect-release.mjs <rust-target> <platform>",
  );
}
const extensions = {
  windows: ["-setup.exe"],
  linux: [".deb", ".AppImage"],
  macos: [".dmg"],
}[platform];
if (!extensions) throw new Error(`Unsupported platform: ${platform}`);
const destination = resolve("release-artifacts");
mkdirSync(destination, { recursive: true });
const found = [];
function walk(directory) {
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    const path = join(directory, entry.name);
    if (entry.isDirectory() && !entry.name.endsWith(".app")) walk(path);
    else if (
      entry.isFile() &&
      extensions.some((ext) => entry.name.endsWith(ext))
    ) {
      // GitHub changes spaces in asset names to dots during upload. Normalize
      // before generating checksums so the manifest names match the downloads.
      const assetName = basename(path).replace(/\s+/g, ".");
      copyFileSync(path, join(destination, assetName));
      found.push(assetName);
    }
  }
}
walk(resolve("src-tauri", "target", target, "release", "bundle"));
for (const extension of extensions) {
  if (!found.some((name) => name.endsWith(extension))) {
    throw new Error(`Missing ${extension} package for ${target}`);
  }
}
console.log(found.join("\n"));
