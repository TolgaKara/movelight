// Downloads the Stockfish release for this computer into src-tauri/binaries, where
// Tauri expects programs that ship with the application.
//
//     node scripts/setup-engine.ts

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";

const RELEASE =
  "https://github.com/official-stockfish/Stockfish/releases/download/sf_19";

interface Build {
  archive: string;
  sha256: string;
  /** Tauri finds the program by this name. */
  target: string;
  /** The only part of the macOS program that this computer needs. */
  part?: string;
}

const MACOS = {
  archive: "stockfish-macos-universal.tar.gz",
  sha256: "a1f0e3bcc5a6927a11fe6fc8e54a779754645f3c2bae2cf13420fd1957adaa77",
};

const BUILDS: Partial<Record<string, Build>> = {
  "darwin-arm64": { ...MACOS, target: "aarch64-apple-darwin", part: "arm64" },
  // The Intel part reads its neural network from the other one, so it needs both.
  "darwin-x64": { ...MACOS, target: "x86_64-apple-darwin" },
  "linux-arm64": {
    archive: "stockfish-linux-arm64-universal.tar.gz",
    sha256: "fe26cfd1d9db4c8af3d21e24d9ff34cacb31c1f940085a7583da11796f2bac01",
    target: "aarch64-unknown-linux-gnu",
  },
  "linux-x64": {
    archive: "stockfish-linux-x86-64-universal.tar.gz",
    sha256: "9defc0d4e55d49c65a6d042f3e571a39fcea499ade6dbe741b53b8c65e03611f",
    target: "x86_64-unknown-linux-gnu",
  },
  "win32-arm64": {
    archive: "stockfish-windows-arm64-universal.zip",
    sha256: "8372ad3f0d7276deb2c70f801f541ec7db463219fc6d9c7592864e542aa4f401",
    target: "aarch64-pc-windows-msvc",
  },
  "win32-x64": {
    archive: "stockfish-windows-x86-64-universal.zip",
    sha256: "3c8bf1f9ea66a09350a40df4f632288285ac206d99f33ab5842c408fc30b48a7",
    target: "x86_64-pc-windows-msvc",
  },
};

const computer = `${process.platform}-${process.arch}`;
const build = BUILDS[computer];
if (!build) {
  throw new Error(`There is no Stockfish release for ${computer}.`);
}

const root = join(import.meta.dirname, "..");
const cache = join(root, ".cache");
const binaries = join(root, "src-tauri", "binaries");
const suffix = process.platform === "win32" ? ".exe" : "";
const program = join(binaries, `stockfish-${build.target}${suffix}`);

mkdirSync(cache, { recursive: true });
mkdirSync(binaries, { recursive: true });

const archive = join(cache, build.archive);
if (!existsSync(archive)) {
  const url = `${RELEASE}/${build.archive}`;
  console.log(`Downloading ${url}`);
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`The download failed: ${String(response.status)}`);
  }
  writeFileSync(`${archive}.part`, Buffer.from(await response.arrayBuffer()));
  renameSync(`${archive}.part`, archive);
}
const checksum = createHash("sha256").update(readFileSync(archive)).digest("hex");
if (checksum !== build.sha256) {
  rmSync(archive);
  throw new Error("The download arrived damaged and was removed. Please try again.");
}

const unpacked = mkdtempSync(join(cache, "stockfish-"));
try {
  // Windows ships a tar that reads zip files as well.
  execFileSync("tar", ["-xf", archive, "-C", unpacked]);
  const folder = join(unpacked, "stockfish");
  const name = readdirSync(folder).find((file) => file.startsWith("stockfish-"));
  if (!name) {
    throw new Error("The archive does not contain Stockfish.");
  }
  if (build.part) {
    const only = ["-thin", build.part, "-output", program];
    execFileSync("lipo", [join(folder, name), ...only]);
  } else {
    copyFileSync(join(folder, name), program);
  }
  chmodSync(program, 0o755);
  // The licence has to travel with the program.
  copyFileSync(join(folder, "Copying.txt"), join(binaries, "STOCKFISH-LICENSE.txt"));
} finally {
  rmSync(unpacked, { recursive: true });
}
rmSync(archive);
console.log(`Stockfish is ready: ${program}`);
