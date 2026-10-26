import { createHash } from "node:crypto";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const directory = process.argv[2] ?? "release-artifacts";
const files = readdirSync(directory)
  .filter((name) => /\.(exe|dmg|deb|AppImage)$/.test(name))
  .sort();
if (files.some((name) => /\s/.test(name))) {
  throw new Error(
    "Normalize installer asset names before generating checksums.",
  );
}
for (const suffix of [
  "x64-setup.exe",
  "amd64.deb",
  "amd64.AppImage",
  "aarch64.dmg",
  "x64.dmg",
]) {
  if (!files.some((file) => file.endsWith(suffix)))
    throw new Error(`Missing release package: ${suffix}`);
}
const sums = files.map(
  (name) =>
    `${createHash("sha256")
      .update(readFileSync(join(directory, name)))
      .digest("hex")}  ${name}`,
);
writeFileSync(join(directory, "SHA256SUMS.txt"), `${sums.join("\n")}\n`);
console.log(
  `Verified ${files.length} release packages and wrote SHA256SUMS.txt.`,
);
