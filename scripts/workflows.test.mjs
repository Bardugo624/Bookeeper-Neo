import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync, mkdtempSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";

const read = (p) => readFileSync(new URL(`../${p}`, import.meta.url), "utf8").replace(/\r\n/g, "\n");
const wf = (n) => read(`.github/workflows/${n}`);

// The text of the top-level `on:` block.
function onBlock(text) {
  const m = text.match(/^on:\n((?: .*\n|\n)*)/m);
  assert.ok(m, "no on: block");
  return m[1];
}
const code = (text) => text.split("\n").filter((l) => !l.trim().startsWith("#"));

for (const name of ["vps-deploy.yml", "vps-ops.yml", "updates.yml"]) {
  test(`${name} only starts by hand`, () => {
    const on = onBlock(wf(name));
    assert.match(on, /workflow_dispatch/);
    assert.doesNotMatch(on, /\b(push|pull_request|pull_request_target|schedule)\b/);
  });
}

test("no vps-*.yml workflow has a push trigger", () => {
  for (const n of ["vps-deploy.yml", "vps-ops.yml"]) assert.doesNotMatch(onBlock(wf(n)), /\bpush\b/);
});

test("vps-deploy.yml: target, main only, ready before any ssh", () => {
  const t = wf("vps-deploy.yml");
  assert.match(t, /target:[\s\S]*options: \[server, caddy\]/);
  assert.match(t, /github\.ref != 'refs\/heads\/main'/);
  assert.match(t, /bookeeper-r2\.caddy/);
  const lines = code(t);
  const ready = lines.findIndex((l) => l.includes("updates-r2.mjs ready"));
  const ssh = lines.findIndex((l) => /\b(ssh|scp)\b/.test(l));
  assert.ok(ready >= 0, "no ready line");
  assert.ok(ssh >= 0 && ready < ssh, "ready must come before the first ssh/scp line");
  assert.match(lines[ready - 1] ?? "", /run:|if:|name:/);
});

test("updates.yml: group and main only", () => {
  const t = wf("updates.yml");
  assert.match(t, /group: publish-updates/);
  assert.match(t, /github\.ref != 'refs\/heads\/main'/);
  assert.match(t, /options: \[seed, withdraw\]/);
  assert.match(t, /options: \[stable, beta\]/);
});

test("release.yml: publishes to R2, VPS steps follow the vps output", () => {
  const t = wf("release.yml");
  assert.match(t, /updates-r2\.mjs publish/);
  const job = t.slice(t.indexOf("  publish-updates:"));
  assert.match(job, /UPDATES_REDIRECT" != on/);
  assert.match(job, /vps=true/);
  assert.doesNotMatch(job, /outputs\.go/);
  for (const n of ["SSH setup", "Manifest", "Upload the files, then the manifest"]) {
    const i = job.indexOf(`- name: ${n}`);
    assert.ok(i >= 0, n);
    assert.match(job.slice(i, i + 200), /steps\.gate\.outputs\.vps == 'true'/);
  }
});

test("run.sh writes nothing", () => {
  const lines = code(read("ops/vps/run.sh"));
  const bad = /(^|[\s;|&])(install|cp|mv|rm|tee)\s|systemctl\s+(reload|restart)|(^|[^-=\d])>{1,2}\s*[^&\s]/;
  for (const l of lines) {
    const stripped = l.replace(/'[^']*'/g, "''").replace(/%\{[^}]*\}/g, "");
    assert.doesNotMatch(stripped, bad, l);
  }
});

const site = (n) => read(`ops/vps/deploy/${n}`);
test("bookeeper-r2.caddy redirects updates and keeps the rest", () => {
  const r2 = site("bookeeper-r2.caddy");
  const block = r2.match(/handle_path \/updates\/\* \{\n([\s\S]*?)\n\t\}/);
  assert.ok(block);
  assert.ok(block[1].includes("redir https://updates.neokeeper.dev/v2{uri} 302"));
  const head = (t) => t.split("\n").find((l) => l.endsWith("{") && !l.includes("handle"));
  assert.equal(head(r2), head(site("bookeeper.caddy")));
  const rp = (t) => t.match(/reverse_proxy \S+/)[0];
  assert.equal(rp(r2), "reverse_proxy 127.0.0.1:7842");
  assert.equal(rp(r2), rp(site("bookeeper.caddy")));
});

const hasCaddy = spawnSync("caddy", ["version"], { encoding: "utf8" }).status === 0;
for (const n of ["bookeeper.caddy", "bookeeper-r2.caddy"]) {
  test(`caddy adapts ${n}`, { skip: hasCaddy ? false : "caddy is not on the PATH" }, () => {
    const dir = mkdtempSync(join(tmpdir(), "caddy-"));
    const f = join(dir, "Caddyfile");
    writeFileSync(f, site(n));
    const r = spawnSync("caddy", ["adapt", "--config", f, "--adapter", "caddyfile"], { encoding: "utf8" });
    assert.equal(r.status, 0, r.stderr);
  });
}

// ---- Setup: build, assemble, smoke test ----
const desktopJob = () => {
  const t = wf("release.yml");
  const i = t.indexOf("\n  desktop:");
  return t.slice(i, t.indexOf("\n  release:"));
};
const stepAt = (job, name) => {
  const i = job.indexOf(`- name: ${name}`);
  assert.ok(i >= 0, `no step ${name}`);
  return i;
};

test("release.yml: the light Setup is built and copied before Build, on Windows only", () => {
  const job = desktopJob();
  const i = stepAt(job, "Build the light Setup (windows)");
  assert.ok(i < stepAt(job, "Build\n"));
  const step = job.slice(i, stepAt(job, "DLL dependencies of the light Setup (windows)"));
  assert.match(step, /if: runner\.os == 'Windows'/);
  assert.match(step, /npm run tauri -w @bookeeper\/setup -- build --no-bundle --target "\$TARGET"/);
  assert.match(step, /apps\/desktop\/src-tauri\/windows\/bookeeper-setup\.exe/);
  assert.match(step, /::error::/);
  assert.match(job, /dumpbin/);
  assert.match(job, /vswhere/);
});

test("release.yml: assembly after Collect, then the smoke test with elevation allowed", () => {
  const job = desktopJob();
  const collect = stepAt(job, "Collect");
  const asm = stepAt(job, "Assemble the Setup (windows)");
  const smoke = stepAt(job, "Smoke test the Setup (windows)");
  assert.ok(collect < asm && asm < smoke);
  const a = job.slice(asm, smoke);
  assert.match(a, /runner\.os == 'Windows'/);
  assert.match(a, /scripts\/setup\/assemble\.mjs/);
  assert.match(a, /Bookeeper-Setup-\$\{VERSION\}\.exe/);
  assert.match(a, /nsis/);
  // The bundler puts the unpatched binary back in target/ after packaging: only the installer has the one it installs.
  assert.match(a, /7z e -y -o(\S+) "\$nsis" bookeeper-desktop\.exe/);
  assert.doesNotMatch(a, /release\/bookeeper-desktop\.exe/);
  assert.match(a, /--main "\$main"/);
  assert.match(a, /MAIN_EXE=\$\(pwd -W\)\/\$main/);
  const s = job.slice(smoke, job.indexOf("- uses: actions/upload-artifact@v4", smoke));
  assert.match(s, /BOOKEEPER_SETUP_ALLOW_ELEVATED: "1"/);
  assert.match(s, /scripts\/setup\/smoke\.ps1 -Setup .* -Classic .* -Main /);
});

test("release.yml: macOS DMG background", () => {
  const job = desktopJob();
  assert.match(job, /TAURI_BUNDLER_DMG_IGNORE_CI/);
  const tiff = stepAt(job, "Merge the DMG background");
  assert.ok(tiff < stepAt(job, "Build\n"));
  assert.match(job.slice(tiff), /tiffutil -cathidpicheck/);
  const build = job.slice(stepAt(job, "Build\n"), stepAt(job, "Collect"));
  const hits = build.match(/dmg\/background\.tiff/g) ?? [];
  assert.ok(hits.length >= 2, "TIFF must be in both branches");
  assert.match(build, /retrying once/);
  assert.match(build, /createUpdaterArtifacts/);
});

test("release.yml: the release carries Bookeeper-Setup-*", () => {
  const t = wf("release.yml");
  assert.match(t, /sha256sum [^\n]*Bookeeper-Setup-\*/);
  assert.match(t, /dist\/Bookeeper-Setup-\*/);
});

test("release.yml: check reads apps/setup/package.json", () => {
  const t = wf("release.yml");
  const check = t.slice(t.indexOf("  check:"), t.indexOf("  web:"));
  assert.match(check, /apps\/setup\/package\.json/);
});

test("ci.yml: the Windows job lints and tests the Setup crates", () => {
  const t = wf("ci.yml");
  const job = t.slice(t.indexOf("  desktop-build:"), t.indexOf("  docker:"));
  assert.match(job, /cargo clippy -p bookeeper-setup-core -p bookeeper-setup --all-targets -- -D warnings/);
  assert.match(job, /cargo test -p bookeeper-setup-core -p bookeeper-setup/);
});

test("smoke.ps1: six steps, odd folder, awaited processes", () => {
  const t = read("scripts/setup/smoke.ps1");
  assert.ok(t.includes("C:\\Prova Bookeeper\\Libreria è"));
  assert.match(t, /-Wait -PassThru/);
  for (let n = 1; n <= 6; n++) assert.match(t, new RegExp(`== ${n}\\. `));
  for (const s of ["--smoke-ui", "--quiet", "/P /UPDATE", "_?=", "--delete-data", "cmdkey", "UninstallString"]) {
    assert.ok(t.includes(s), s);
  }
  assert.match(t, /-ArgumentList \$arguments/);
});

test("smoke.ps1: a failure shows the end of the Setup log", () => {
  const t = read("scripts/setup/smoke.ps1");
  const name = /FILE_NAME: &str = "([^"]+)"/.exec(read("crates/bookeeper-setup-core/src/log.rs"))?.[1];
  assert.ok(name);
  assert.ok(t.includes(`Join-Path ([IO.Path]::GetTempPath()) '${name}'`));
  const fail = t.slice(t.indexOf("function Fail"), t.indexOf("function Expect"));
  assert.match(fail, /Get-Content -LiteralPath \$SetupLog -Tail \d+/);
});

test("smoke.ps1: a failure shows what WebView2 left in the Setup's data folders", () => {
  const t = read("scripts/setup/smoke.ps1");
  const prefix = /WEBVIEW_PREFIX: &str = "([^"]+)"/.exec(read("apps/setup/src-tauri/src/window.rs"))?.[1];
  assert.ok(prefix);
  const fail = t.slice(t.indexOf("function Fail"), t.indexOf("function Expect"));
  assert.ok(fail.includes(`'${prefix}*'`));
});

test("release.yml: the smoke test leaves WebView2's arguments to the Setup", () => {
  const job = desktopJob();
  const smoke = stepAt(job, "Smoke test the Setup (windows)");
  const s = job.slice(smoke, job.indexOf("- uses: actions/upload-artifact@v4", smoke));
  assert.doesNotMatch(s, /WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS/);
});

test("smoke.ps1: a stuck --smoke-ui shows WebView2's processes and log, then tries once more", () => {
  const t = read("scripts/setup/smoke.ps1");
  const name = /WEBVIEW_LOG: &str = "([^"]+)"/.exec(read("apps/setup/src-tauri/src/window.rs"))?.[1];
  assert.ok(name);
  assert.ok(t.includes(`Join-Path ([IO.Path]::GetTempPath()) '${name}'`));
  const fail = t.slice(t.indexOf("function Fail"), t.indexOf("function Expect"));
  assert.match(fail, /Get-Content -LiteralPath \$WebviewLog -Tail \d+/);
  const ui = t.slice(t.indexOf("function SmokeUi"), t.indexOf("function ExpectPath"));
  assert.match(ui, /WaitForExit\(\d+\)/);
  assert.match(ui, /msedgewebview2\.exe/);
  assert.match(ui, /--type=/);
  const step = t.slice(t.indexOf("== 1. --smoke-ui"), t.indexOf("== 2. quiet install"));
  assert.match(step, /SmokeUi 1/);
  assert.match(step, /SmokeUi 2/);
  assert.match(step, /Fail '--smoke-ui: exit code'/);
});

// ---- Reader e2e ----
test("reader-e2e.yml: starts on pull requests, branch pushes and by hand, for the reader's files", () => {
  const on = onBlock(wf("reader-e2e.yml"));
  assert.match(on, /workflow_dispatch/);
  assert.match(on, /pull_request:/);
  assert.match(on, /branches-ignore: \[main\]/);
  for (const p of ["packages/reader/**", "apps/*/reader-frame.html", ".github/workflows/reader-e2e.yml"]) {
    assert.ok(on.includes(`"${p}"`), p);
  }
  assert.doesNotMatch(on, /\b(schedule|pull_request_target)\b/);
});

test("reader-e2e.yml: books checked, three engines, test, report", () => {
  const t = wf("reader-e2e.yml");
  assert.match(t, /make-epubs\.mjs\n\s+git diff --exit-code/);
  assert.match(t, /playwright@1\.63\.0/);
  assert.match(t, /\$RUNNER_TEMP\/pw/);
  assert.match(t, /playwright install --with-deps chromium webkit firefox/);
  assert.match(t, /npm run test:e2e -w @bookeeper\/reader/);
  assert.match(t, /reader-e2e\.json/);
  assert.ok(t.indexOf("upload-artifact") > t.indexOf("test:e2e"));
});

test("the reader trial is gone", () => {
  for (const p of [".github/workflows/reader-trial.yml", "scripts/reader-trial", "apps/mobile/public/prova-lettore"]) {
    assert.ok(!existsSync(new URL(`../${p}`, import.meta.url)), p);
  }
});

test("the_google_key_reaches_the_server_without_being_printed", () => {
  const compose = read("ops/vps/deploy/docker-compose.yml");
  assert.match(compose, /^\s+BOOKEEPER_GOOGLE_BOOKS_KEY: \$\{BOOKEEPER_GOOGLE_BOOKS_KEY:-\}\s*$/m);
  const text = wf("vps-deploy.yml");
  const lines = code(text);
  const write = lines.findIndex((l) => l.includes("/opt/bookeeper/.env"));
  const deploy = lines.findIndex((l) => l.includes("bash /opt/bookeeper/deploy.sh"));
  assert.ok(write > 0 && write < deploy, ".env is written before deploy.sh");
  assert.match(lines.join("\n"), /chmod 600 \/opt\/bookeeper\/\.env/);
  // The secret goes through an env var into printf, then ssh's stdin.
  assert.match(text, /GOOGLE_BOOKS_API_KEY: \$\{\{ secrets\.GOOGLE_BOOKS_API_KEY \}\}/);
  assert.match(text, /printf 'BOOKEEPER_GOOGLE_BOOKS_KEY=%s\\n' "\$GOOGLE_BOOKS_API_KEY" \|/);
  // Nowhere else: not in a command line, not echoed.
  for (const l of lines) {
    if (l.includes("secrets.GOOGLE_BOOKS_API_KEY")) continue;
    if (/printf 'BOOKEEPER_GOOGLE_BOOKS_KEY/.test(l)) continue;
    assert.doesNotMatch(l, /GOOGLE_BOOKS_API_KEY/, l);
  }
  assert.doesNotMatch(text, /ssh vps '[^']*GOOGLE_BOOKS/);
  assert.doesNotMatch(text, /echo[^\n]*GOOGLE_BOOKS/);
});

test("the_env_file_is_written_through_a_private_temporary_file", () => {
  const lines = code(wf("vps-deploy.yml"));
  const cmd = lines.find((l) => l.includes("mktemp"));
  assert.ok(cmd, "an ssh command uses mktemp");
  assert.match(cmd, /^\s*ssh vps '/);
  assert.match(cmd, /umask 077/);
  assert.match(cmd, /mktemp \/opt\/bookeeper\/\.env\.XXXXXX/);
  assert.match(cmd, /mv -f "\$t" \/opt\/bookeeper\/\.env/);
  assert.ok(cmd.indexOf("mktemp") < cmd.indexOf("cat >") && cmd.indexOf("cat >") < cmd.indexOf("mv -f"));
  assert.doesNotMatch(cmd, /cat > \/opt\/bookeeper\/\.env/);
});

// ---- Server image and Bookeeper Admin ----
const jobText = (from, to) => {
  const t = wf("release.yml");
  const i = t.indexOf(`\n  ${from}:`);
  assert.ok(i >= 0, from);
  const j = to ? t.indexOf(`\n  ${to}:`, i + 1) : -1;
  return t.slice(i, j < 0 ? undefined : j);
};
const stepBody = (job, name) => {
  const i = stepAt(job, name);
  const next = job.indexOf("\n      - ", i + 1);
  return job.slice(i, next < 0 ? undefined : next);
};

test("release.yml: the docker job exports, signs without printing the key, uploads only when signed", () => {
  const job = jobText("docker", "desktop");
  assert.ok(stepAt(job, "Export the server images") > stepAt(job, "Image reports the version"));
  const exp = stepBody(job, "Export the server images");
  assert.match(exp, /docker buildx build --platform "linux\/\$\{arch\}"/);
  assert.match(exp, /type=docker,dest=/);
  assert.match(exp, /-t "bookeeper-server:\$\{VERSION\}"/);
  assert.match(exp, /gzip -9/);
  assert.match(stepBody(job, "The exported image loads under the right name"), /docker load/);
  assert.match(stepBody(job, "Server manifest"), /scripts\/server-manifest\.mjs --dir server-images/);
  assert.match(stepBody(job, "Server manifest"), /scripts\/release-notes\.mjs/);
  const sign = stepBody(job, "Sign the server manifest");
  assert.match(sign, /npx --yes @tauri-apps\/cli@2\.12\.6 signer sign server-manifest\.json/);
  assert.match(sign, /TAURI_SIGNING_PRIVATE_KEY: \$\{\{ secrets\.TAURI_SIGNING_PRIVATE_KEY \}\}/);
  assert.match(sign, /TAURI_SIGNING_PRIVATE_KEY_PASSWORD: \$\{\{ secrets\.TAURI_SIGNING_PRIVATE_KEY_PASSWORD \}\}/);
  assert.match(sign, /::warning::/);
  assert.doesNotMatch(code(sign.split("run: |")[1]).join("\n"), /\$\{\{/);
  const up = job.slice(job.indexOf("name: server-images") - 120);
  assert.match(up.slice(0, 400), /if: steps\.sign\.outputs\.signed == 'true'/);
  assert.match(job, /actions\/setup-node@v4/);
});

test("release.yml: desktop builds Bookeeper Admin after Collect and uploads admin-* artifacts", () => {
  const job = desktopJob();
  const collect = stepAt(job, "Collect\n");
  const build = stepAt(job, "Build Bookeeper Admin");
  const coll = stepAt(job, "Collect Bookeeper Admin");
  assert.ok(collect < build && build < coll);
  const b = stepBody(job, "Build Bookeeper Admin");
  assert.match(b, /npm run tauri build -w @bookeeper\/admin -- --target "\$TARGET" --config "\$cfg"/);
  assert.match(b, /createUpdaterArtifacts/);
  assert.match(b, /retrying once/);
  assert.doesNotMatch(b, /background/);
  const c = stepBody(job, "Collect Bookeeper Admin");
  assert.match(c, /out\/admin-installers/);
  assert.match(c, /out\/admin-updates/);
  assert.match(c, /s\/\^Bookeeper Admin_\/Bookeeper-Admin_\//);
  assert.match(c, /Bookeeper-Admin_\$\{VERSION\}_\$\{ARCH\}\.app\.tar\.gz/);
  assert.match(job, /name: admin-installers-\$\{\{ matrix\.name \}\}/);
  assert.match(job, /name: admin-updates-\$\{\{ matrix\.name \}\}/);
  // the Setup is assembled from the app's installer, never Admin's
  assert.match(stepBody(job, "Assemble the Setup (windows)"), /-name 'Bookeeper_\*-setup\.exe'/);
});

test("release.yml: publish-updates publishes the server images and Admin, and sends neither to the VPS", () => {
  const job = jobText("publish-updates");
  assert.match(job, /updates-r2\.mjs publish-server --version "\$VERSION" --dir server-images --base "\$UPDATES_BASE"/);
  assert.match(job, /updates-r2\.mjs publish --version "\$VERSION" --updates admin-updates --installers admin-installers [^\n]*--base "\$UPDATES_BASE\/admin"/);
  assert.match(job, /name: server-images\n\s+path: server-images/);
  assert.match(job, /pattern: admin-updates-\*\n\s+path: admin-updates/);
  assert.match(job, /pattern: admin-installers-\*\n\s+path: admin-installers/);
  const vps = job.slice(job.indexOf("- name: Manifest"));
  assert.doesNotMatch(vps, /admin|server-images/i);
  assert.match(stepBody(job, "Publish Bookeeper Admin to R2"), /steps\.gate\.outputs\.admin == 'true'/);
  assert.match(stepBody(job, "Publish the server images to R2"), /steps\.gate\.outputs\.server == 'true'/);
});

test("release.yml: the release signs Admin's checksums too, check reads apps/admin", () => {
  const t = wf("release.yml");
  assert.match(t, /sha256sum [^\n]*Bookeeper-Admin_\*/);
  assert.match(t, /dist\/Bookeeper-Admin_\*/);
  assert.match(jobText("release", "publish-updates"), /pattern: admin-installers-\*\n\s+path: dist/);
  assert.match(jobText("check", "web"), /apps\/admin\/package\.json/);
});

test("ci.yml: the Windows job builds Admin, lints and tests its crates", () => {
  const t = wf("ci.yml");
  const job = t.slice(t.indexOf("  desktop-build:"), t.indexOf("  docker:"));
  assert.match(job, /npm run build -w @bookeeper\/admin/);
  assert.match(job, /cargo clippy -p bookeeper-admin-core -p bookeeper-admin --all-targets -- -D warnings/);
  assert.match(job, /cargo test -p bookeeper-admin-core/);
});

test("release.yml: no step echoes the signing key", () => {
  for (const l of code(wf("release.yml"))) {
    if (/\b(echo|printf)\b/.test(l)) assert.doesNotMatch(l, /\$\{?TAURI_SIGNING_PRIVATE_KEY/, l);
    if (!/^\s*TAURI_SIGNING_PRIVATE_KEY/.test(l)) assert.doesNotMatch(l, /secrets\.TAURI_SIGNING/, l);
  }
});
