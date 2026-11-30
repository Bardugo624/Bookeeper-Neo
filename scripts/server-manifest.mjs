#!/usr/bin/env node
// Writes `server-manifest.json`: the server images Bookeeper Admin installs from the site.
//
//   node scripts/server-manifest.mjs --dir <images> --version <v> [--notes-file <f>] --out <file>
//
// The folder holds `bookeeper-server-<v>-linux-amd64.tar.gz` and `...-linux-arm64.tar.gz`;
// both are required. The manifest records each file's size and SHA-256.
import { createHash } from "node:crypto";
import { readFileSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const CADDY_IMAGE = "caddy:2-alpine";
export const ARCHES = ["amd64", "arm64"];

/** The manifest for the images in `dir`. A missing image is an error. */
export function buildServerManifest({ dir, version, notes = "", now = new Date() }) {
  const images = {};
  for (const arch of ARCHES) {
    const file = `bookeeper-server-${version}-linux-${arch}.tar.gz`;
    let bytes;
    try {
      bytes = readFileSync(join(dir, file));
    } catch {
      throw new Error(`missing image ${file} in ${dir}: amd64 and arm64 are both required`);
    }
    images[`linux-${arch}`] = {
      file,
      size: statSync(join(dir, file)).size,
      sha256: createHash("sha256").update(bytes).digest("hex"),
    };
  }
  return {
    version,
    pub_date: now.toISOString().replace(/\.\d{3}Z$/, "Z"),
    notes: notes.trim(),
    caddy_image: CADDY_IMAGE,
    images,
  };
}

function main(argv) {
  const a = {};
  for (let i = 0; i < argv.length; i++) {
    const k = argv[i];
    if (["--dir", "--version", "--notes-file", "--out"].includes(k) && i + 1 < argv.length) a[k.slice(2)] = argv[++i];
    else throw new Error(`bad argument: ${k}`);
  }
  for (const k of ["dir", "version", "out"]) if (!a[k]) throw new Error(`missing --${k}`);
  const notes = a["notes-file"] ? readFileSync(a["notes-file"], "utf8") : "";
  const m = buildServerManifest({ dir: a.dir, version: a.version, notes });
  writeFileSync(a.out, `${JSON.stringify(m, null, 2)}\n`);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    main(process.argv.slice(2));
  } catch (e) {
    console.error(`error: ${e.message}`);
    process.exit(1);
  }
}
