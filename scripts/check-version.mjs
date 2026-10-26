import { readFileSync } from "node:fs";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const pkg = JSON.parse(read("../package.json"));
const lock = JSON.parse(read("../package-lock.json"));
const tauri = JSON.parse(read("../src-tauri/tauri.conf.json"));
const cargoVersion = read("../src-tauri/Cargo.toml").match(
  /^\[package\][\s\S]*?^version\s*=\s*"([^"]+)"/m,
)?.[1];
const cargoLockVersion = read("../src-tauri/Cargo.lock").match(
  /\[\[package\]\]\r?\nname = "workspace-harbor"\r?\nversion = "([^"]+)"/,
)?.[1];
if (!/^\d+\.\d+\.\d+$/.test(pkg.version)) {
  throw new Error("Use a stable semantic version (major.minor.patch).");
}
for (const [file, version] of Object.entries({
  "package-lock.json": lock.version,
  "package-lock.json root": lock.packages?.[""]?.version,
  "tauri.conf.json": tauri.version,
  "Cargo.toml": cargoVersion,
  "Cargo.lock": cargoLockVersion,
})) {
  if (version !== pkg.version) {
    throw new Error(`${file}: expected ${pkg.version}, got ${version}`);
  }
}
const tag =
  process.env.GITHUB_REF_TYPE === "tag"
    ? process.env.GITHUB_REF_NAME
    : undefined;
if (tag && tag !== `v${pkg.version}`) {
  throw new Error(`Tag ${tag} does not match version v${pkg.version}.`);
}
console.log(
  `All package versions match ${pkg.version}${tag ? ` (${tag})` : ""}.`,
);
