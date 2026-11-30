import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { buildServerManifest, CADDY_IMAGE } from "./server-manifest.mjs";

function images(arches = ["amd64", "arm64"]) {
  const dir = mkdtempSync(join(tmpdir(), "srvman-"));
  for (const a of arches) writeFileSync(join(dir, `bookeeper-server-2.6.0-linux-${a}.tar.gz`), `image-${a}`);
  return dir;
}
const sha = (s) => createHash("sha256").update(s).digest("hex");

test("builds the manifest with size and sha256", () => {
  const dir = images();
  try {
    const m = buildServerManifest({ dir, version: "2.6.0", notes: "Notes\n", now: new Date("2026-12-01T10:00:00.000Z") });
    assert.equal(m.version, "2.6.0");
    assert.equal(m.pub_date, "2026-12-01T10:00:00Z");
    assert.equal(m.notes, "Notes");
    assert.deepEqual(m.images["linux-amd64"], {
      file: "bookeeper-server-2.6.0-linux-amd64.tar.gz", size: "image-amd64".length, sha256: sha("image-amd64"),
    });
    assert.equal(m.images["linux-arm64"].sha256, sha("image-arm64"));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("fails without both architectures", () => {
  const dir = images(["amd64"]);
  try {
    assert.throws(() => buildServerManifest({ dir, version: "2.6.0" }), /linux-arm64\.tar\.gz/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("uses the caddy image constant", () => {
  const dir = images();
  try {
    assert.equal(CADDY_IMAGE, "caddy:2-alpine");
    assert.equal(buildServerManifest({ dir, version: "2.6.0" }).caddy_image, CADDY_IMAGE);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
