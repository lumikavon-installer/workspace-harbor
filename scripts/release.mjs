import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import "./check-version.mjs";
const pkg = JSON.parse(
  readFileSync(new URL("../package.json", import.meta.url)),
);
const tauri = JSON.parse(
  readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url)),
);
const cargo = readFileSync(
  new URL("../src-tauri/Cargo.toml", import.meta.url),
  "utf8",
);
if (
  tauri.version !== pkg.version ||
  !cargo.includes(`version = "${pkg.version}"`)
)
  throw new Error("Package, Cargo and Tauri versions must match.");
const run = (args) => {
  const result = spawnSync("git", args, { encoding: "utf8", shell: false });
  if (result.status !== 0)
    throw new Error(result.stderr.trim() || `git ${args[0]} failed`);
  return result.stdout.trim();
};
if (run(["status", "--porcelain"]))
  throw new Error("Commit your changes before releasing.");
const branch = run(["branch", "--show-current"]);
if (!branch) throw new Error("Release from a branch, not a detached HEAD.");
run(["remote", "get-url", "origin"]);
const tag = `v${pkg.version}`;
if (run(["tag", "--list", tag])) {
  if (run(["rev-parse", `${tag}^{}`]) !== run(["rev-parse", "HEAD"])) {
    throw new Error(
      `${tag} points to another commit. Bump all version fields for the next release.`,
    );
  }
} else {
  run(["tag", "-a", tag, "-m", `Workspace Harbor ${pkg.version}`]);
}
// --atomic ensures the branch and tag advance together, or neither does.
run(["push", "--atomic", "origin", branch, tag]);
console.log(
  `Pushed ${branch} and ${tag}. Follow the GitHub Actions release workflow for build/signing status.`,
);
