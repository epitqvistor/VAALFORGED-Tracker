// Builds the signed installer and the files of a release in `out/<version>/`. It publishes nothing; it only says how.
//   npm run release
// The private key is the publisher's: TAURI_SIGNING_PRIVATE_KEY, or the file ~/.tauri/vaalforged-tracker.key.
import { execSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const app = path.dirname(fileURLToPath(import.meta.url));
const read = (file) => fs.readFileSync(path.join(app, file), "utf8").replace(/\r/g, "");
const REPO = "https://github.com/epitqvistor/VAALFORGED-Tracker";
const { version, productName } = JSON.parse(read("src-tauri/tauri.conf.json"));
const stop = (why) => {
  console.error(why);
  process.exit(1);
};

if (JSON.parse(read("package.json")).version !== version || !read("Cargo.toml").includes(`version = "${version}"`)) stop("The version is not the same everywhere.");
const changes = read("CHANGELOG.md").split(/^## /m).find((part) => part.startsWith(`${version}\n`));
if (!changes) stop(`CHANGELOG.md has no entry for ${version}.`);
const notes = changes.slice(version.length).trim();

const key = process.env.TAURI_SIGNING_PRIVATE_KEY ?? path.join(os.homedir(), ".tauri", "vaalforged-tracker.key");
const env = { ...process.env, TAURI_SIGNING_PRIVATE_KEY: key, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? "" };
// Left over from trying things out, these would end up in the release.
delete env.TAURI_CONFIG;
const extra = path.join(os.tmpdir(), `vaalforged-release-${process.pid}.json`);
fs.writeFileSync(extra, JSON.stringify({ bundle: { createUpdaterArtifacts: true } }));
try {
  execSync(`npx tauri build --config "${extra}"`, { cwd: app, env, stdio: "inherit" });
} finally {
  fs.rmSync(extra);
}

const built = path.join(app, "target/release/bundle/nsis", `${productName}_${version}_x64-setup.exe`);
// GitHub turns spaces into dots, and the address has to match.
const name = path.basename(built).replaceAll(" ", ".");
const out = path.join(app, "out", version);
fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(out, { recursive: true });
fs.copyFileSync(built, path.join(out, name));
fs.writeFileSync(path.join(out, "notes.md"), `${notes}\n`);
fs.writeFileSync(
  path.join(out, "latest.json"),
  `${JSON.stringify({ version, notes, pub_date: new Date().toISOString(), platforms: { "windows-x86_64": { signature: fs.readFileSync(`${built}.sig`, "utf8").trim(), url: `${REPO}/releases/download/v${version}/${name}` } } }, null, 2)}\n`,
);
console.log(`\nReady in ${out}. After the commit is on main, publish it with:
  gh release create v${version} "${path.join(out, name)}" "${path.join(out, "latest.json")}" --repo ${REPO.slice(19)} --target main --title "${version}" --notes-file "${path.join(out, "notes.md")}"`);
