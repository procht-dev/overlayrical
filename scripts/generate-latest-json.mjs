import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(__dirname, "..");

const tauriConfPath = resolve(repoRoot, "src-tauri", "tauri.conf.json");
const tauriConf = JSON.parse(readFileSync(tauriConfPath, "utf8"));
const version = String(tauriConf.version || "").trim();
if (!version) {
  console.error("Could not read version from src-tauri/tauri.conf.json");
  process.exit(1);
}

const nsisDir = resolve(repoRoot, "src-tauri", "target", "release", "bundle", "nsis");
const installerName = `Overlayrical_${version}_x64-setup.exe`;
const sigPath = resolve(nsisDir, `${installerName}.sig`);
const outPath = resolve(nsisDir, "latest.json");

if (!existsSync(sigPath)) {
  console.error(
    `Missing signature file: ${sigPath}\n` +
      `Build with TAURI_SIGNING_PRIVATE_KEY set so Tauri produces the .sig artifact.`,
  );
  process.exit(1);
}

const signature = readFileSync(sigPath, "utf8").trim();
if (!signature) {
  console.error(`Signature file is empty: ${sigPath}`);
  process.exit(1);
}

const notesArg = process.argv.slice(2).join(" ").trim();
const notes =
  notesArg ||
  process.env.RELEASE_NOTES?.trim() ||
  `Overlayrical v${version} is available. See GitHub Releases for full release notes.`;

const manifest = {
  version,
  notes,
  pub_date: new Date().toISOString(),
  platforms: {
    "windows-x86_64": {
      signature,
      url: `https://github.com/procht-dev/overlayrical/releases/download/v${version}/${installerName}`,
    },
  },
};

writeFileSync(outPath, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
console.log(`Generated ${outPath} for Overlayrical v${version}`);
