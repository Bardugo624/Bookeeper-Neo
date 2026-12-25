# Fase 15 — il contratto

La specifica è `docs/superpowers/specs/2026-11-30-admin-server-di-casa-design.md`. Qui ci sono i nomi, i tipi, i comandi e i testi esatti. Ogni task legge le sezioni che la riguardano e non inventa nomi diversi.

> **Da aggiornare prima di scrivere le task** (risposte del proprietario, 25 dicembre 2026; sono nella specifica):
>
> 1. **Fuori casa esce da questo passo.** Vanno tolti: `compose_caddy_home`, `public_url` su `Home` per `HomeServer`, `(Caddy{..}, HomeServer)`, `homeCheckOutside`, e il blocco «Anche da fuori casa» di `AddressStep`.
> 2. **La copia al giorno** in `data/copie/` è un lavoro nuovo del server (`bookeeper-server`), non di Admin. Manca del tutto qui sotto.
> 3. **DSM è «beta»:** serve la scritta nel profilo e nei testi.

Abbreviazioni dei percorsi:

- `core/` = `crates/bookeeper-admin-core/src`;
- `tauri/` = `apps/admin/src-tauri/src`;
- `ui/` = `apps/admin/src`;
- `it/` e `en/` = `packages/i18n/src/locales/it` e `packages/i18n/src/locales/en`.

## §0 Regole per tutte le task

- «Su questo computer» (`local`) e «Su una VPS» (`vps`) non cambiano comportamento. I loro test passano senza modifiche, tranne quelli che una task elenca.
- Il posto nuovo si chiama `homeServer` (Rust `Place::HomeServer`). I profili sono `dsm` e `debian`.
- **La password di sudo:**
  - non va mai in un log, in una riga tecnica, nel record, nel diario o nel portachiavi;
  - in Rust vive in un `Zeroizing<String>`;
  - nell'interfaccia sta solo nello stato del campo, e si svuota dopo la chiamata.
- Il codice, i commenti e i nomi seguono lo stile del modulo che si tocca. I testi dell'interfaccia sono in italiano e in inglese.
- Ogni chiave i18n nuova esiste in `it/` e in `en/` (lo controlla `adminTranslationKeys.test.ts`).

## §1 Il modello (Rust) e il ponte (TypeScript)

### `core/model.rs`

```rust
pub enum Place { Local, Vps, HomeServer }                 // "local" | "vps" | "homeServer"

pub enum HomeProfile { Dsm, Debian }                       // "dsm" | "debian"

/// How the user gets to Docker on the server of the home.
pub enum HomeSudo { Root, Rule, NeedsRule, NoSudo }        // "root" | "rule" | "needsRule" | "noSudo"

#[serde(rename_all = "camelCase")]
pub struct HomeSystem {
    pub profile: HomeProfile,
    /// «DSM 7.2.1-69057», «Debian 12», «Ubuntu 24.04», «Raspberry Pi OS 12».
    pub name: String,
    /// The version is one Admin knows: DSM ≥ 7.2.1; Debian 12/13; Ubuntu 22.04/24.04.
    pub supported: bool,
    pub user: String,
    pub uid: u32,
    pub gid: u32,
    /// `$HOME` of the user.
    pub home: String,
    /// The absolute path of `docker`.
    pub docker: String,
    /// DSM: the shared folder `docker` (`/volume1/docker`); Debian: `None`.
    pub share: Option<String>,
    /// The server folder; `None` on a DSM without the shared folder `docker`.
    pub dir: Option<String>,
    pub sudo: HomeSudo,
}

#[serde(rename_all = "camelCase")]
pub struct OutsideCheck {
    pub domain: String,
    pub reachable: bool,
    pub certificate_valid: bool,
    pub version: Option<String>,
}
```

- **`ServerRecord`:** gains `#[serde(default)] pub home: Option<HomeSystem>`. For `homeServer`, `vps` holds the SSH target (address, port, user), exactly as for a VPS.
- **`AddressChoice::Home`:** becomes `Home { lan_ip: String, port: u16, #[serde(default, skip_serializing_if = "Option::is_none")] public_url: Option<String> }`. A record written by 2.6.2 still reads.
- **`CheckId`:** + `Permissions` ("permissions"), `Folder` ("folder").
- **`CheckFix`:** + `GrantSudo` ("grantSudo"), `InstallDockerSudo` ("installDockerSudo"), `InstallContainerManager` ("installContainerManager"), `CreateDockerShare` ("createDockerShare").
- **`OpKind`:** + `Permissions` ("permissions").
- **`StepId`:** + `SudoRule` ("sudoRule").
- **`JournalKind`:** + `SudoGranted` ("sudoGranted").
- **`ProblemId`:** + `SudoRuleMissing` ("sudoRuleMissing"), `DockerOffHome` ("dockerOffHome").
- **`ActionId`:** + `RestoreSudo` ("restoreSudo").

### `core/error.rs`

`ErrorCode` gains these codes (snake_case, like the others):

| Codice | Quando |
|---|---|
| `unsupported_system` | Il server di casa non è DSM né Debian/Ubuntu. Il dettaglio è il nome letto. |
| `no_sudo` | L'utente non è root e non può usare `sudo`. |
| `sudo_password_wrong` | `sudo -S` rifiuta la password. |
| `sudo_rule_rejected` | `visudo -cf` rifiuta la regola, oppure dopo `install` il permesso non vale. |
| `sudo_rule_missing` | Un comando `docker` trova `sudo` che chiede la password. |
| `home_missing` | La cartella home dell'utente non c'è (DSM senza «Home utente»). |

### `ui/bridge/types.ts` and `ui/bridge/shapes.fixture.json`

- The same names, camelCase:
  - `Place = 'local' | 'vps' | 'homeServer'`;
  - `HomeProfile`, `HomeSudo`, `HomeSystem`, `OutsideCheck`;
  - `home?: HomeSystem | null` wherever a record or summary carries `vps` today;
  - the new values of `CheckId`, `CheckFix`, `OpKind`, `StepId`, `JournalKind`, `ProblemId`, `ActionId` and `ErrorCode`;
  - `AddressChoice` home `{ kind: 'home'; lanIp: string; port: number; publicUrl?: string }`.
- **`Bridge`** gains:

```ts
homeAddress(id: ServerId): Promise<string>;
homeGrantSudo(id: ServerId, password: string): Promise<OpOutcome>;
homeInstallDocker(id: ServerId, password: string): Promise<OpOutcome>;
homeCheckOutside(id: ServerId, domain: string): Promise<OutsideCheck>;
```

- `shapes.fixture.json` gets one example of each new shape. The round-trip tests (`crates/bookeeper-admin-core/tests/bridge_shapes.rs`, `ui/bridge/shapes.test.ts`) pass on them.

## §2 L'host: la politica di sudo

### `core/host.rs`

```rust
pub enum SudoMode {
    /// root: never `sudo`.
    Never,
    /// Today's VPS: `sudo -n` for the commands marked `sudo`, and for files at absolute paths.
    Marked,
    /// A server of the home: `sudo -n` for every `docker` command, and only for `docker`.
    DockerOnly,
    /// One operation with the password: `sudo -S -p ''` for the commands marked `sudo`, and for
    /// files at absolute paths. The password goes first on stdin.
    Password(Zeroizing<String>),
}

pub struct HostPolicy { pub sudo: SudoMode, pub docker: Option<String> }   // Default: Marked, None

pub struct Rendered { pub line: String, pub stdin: Option<Zeroizing<Vec<u8>>> }

pub fn render(cmd: &Cmd, policy: &HostPolicy) -> Rendered;
```

**`render`:**

1. **The program:** `docker`, when `policy.docker` is `Some(path)`, becomes `path`, as it is (an absolute path needs no quotes).
2. **The prefix:**
   - `Never`: none;
   - `Marked`: `sudo -n ` if `cmd.sudo`;
   - `DockerOnly`: `sudo -n ` if and only if `cmd.program == "docker"`, whatever `cmd.sudo` says;
   - `Password`: `sudo -S -p '' ` if `cmd.sudo`.
3. **stdin:** with `Password` and the prefix, stdin is `password + "\n" + cmd.stdin`. Otherwise it is `cmd.stdin`.
4. **The folder:** `cd <cwd> && ` in front, as today.

**`Host`** gains `fn line(&self, cmd: &Cmd) -> String`. The default is `cmd.display()`; `SshHost` and `FakeHost` return `render(cmd, policy).line`. `run_logged` and every technical line of a command use `host.line(cmd)`, so «Dettagli tecnici» show what runs. They never show stdin.

**`pub fn sudo_failure(line: &str, out: &Output) -> Option<AdminError>`**, shared by `SshHost` and `FakeHost`:

- the line starts with `sudo -n `, the exit is not 0, and stderr contains `a password is required` → `sudo_rule_missing`;
- the line starts with `sudo -S `, the exit is not 0, and stderr contains `incorrect password` or `Sorry, try again` → `sudo_password_wrong`.

`run` and `run_streaming` return that error in place of the output.

**Files:**

- `write_file` and `read_file` use `sudo` for an absolute path only with `Marked` and `Password`; with `Password`, the password goes first on stdin.
- With `Never` and `DockerOnly`, they never use `sudo`.

**`FakeHost`:**

- it has a `policy` (default `Marked`, `docker: None`, so every existing test keeps its lines);
- `fn set_policy(&self, policy: HostPolicy)`;
- `commands()` returns `render(cmd).line` (never the password);
- `fn stdins(&self) -> Vec<Option<Vec<u8>>>` returns what each command got on stdin, in order, for the tests;
- it applies `sudo_failure` like `SshHost`.

### `core/ssh.rs`

- `SshHost` keeps the policy in place of `sudo: AtomicBool` (`Mutex<HostPolicy>`).
- `fn set_policy(&self, p: HostPolicy)` and `fn policy_sudo(&self) -> SudoMode` (without the password: `Password` shows as `Marked`).
- `sudo()` and `set_sudo(bool)` stay, for the code that uses them: `true` is `Marked`, `false` is `Never`. Both keep the `docker` path.

## §3 Il profilo: `core/home.rs` (nuovo)

```rust
pub const RULE_FILE: &str = "/etc/sudoers.d/bookeeper-admin";
pub const RULE_TEMP: &str = ".bookeeper-admin-sudoers";
pub const DSM_DOCKER: &str = "/usr/local/bin/docker";
pub const DSM_MIN: (u32, u32, u32) = (7, 2, 1);
pub const CONTAINER_MANAGER_MIN: &str = "24.0.2-1542";

pub async fn detect(host: &dyn Host) -> Result<HomeSystem, AdminError>;
pub async fn home_sudo(host: &dyn Host, uid: u32, docker: &str) -> Result<HomeSudo, AdminError>;
pub fn policy_for(system: &HomeSystem) -> HostPolicy;
pub fn rule_text(user: &str, docker: &str) -> Result<String, AdminError>;
pub async fn grant_docker_rule(host: &dyn Host, system: &HomeSystem, sink: &dyn Sink, id: &ServerId) -> Result<(), AdminError>;
pub async fn container_manager_version(host: &dyn Host) -> Result<Option<String>, AdminError>;
pub fn version_at_least(have: &str, need: &str) -> bool;
pub async fn check_outside(net: &dyn Net, domain: &str) -> OutsideCheck;
pub fn images_dir(layout: &Layout, system: &HomeSystem, dir_writable: bool) -> String;
```

**`detect`:** no command is marked `sudo`. In this order:

1. **DSM:** `cat /etc.defaults/VERSION`. The lines are `key="value"`.
   - With `os_name="DSM"`, the profile is `Dsm`.
   - `name` is `DSM <productversion>-<buildnumber>`.
   - `supported` is `productversion` ≥ 7.2.1. Compare numerically, part by part; a missing part counts as 0.
2. **Otherwise:** `cat /etc/os-release`, with the parser in `install.rs` (make it `pub(crate)`).
   - `ID=debian` with `VERSION_ID` 12 or 13, or `ID=ubuntu` with 22.04 or 24.04: profile `Debian`, `supported: true`.
   - `ID` debian, ubuntu or raspbian with another version: profile `Debian`, `supported: false`.
   - `name` is `Raspberry Pi OS <VERSION_ID>` when `test -e /etc/rpi-issue` succeeds. Otherwise `Debian <VERSION_ID>` or `Ubuntu <VERSION_ID>`.
3. **Anything else:** `unsupported_system`, with `PRETTY_NAME` (or the output of `uname -s`) as the detail.
4. **The user:** `id -un`, `id -u`, `id -g`, and `sh -c 'printf %s "$HOME"'`.
5. **`docker`:**
   - DSM: `DSM_DOCKER`;
   - Debian: `sh -c 'command -v docker'` when it prints a path, otherwise `/usr/bin/docker`.
6. **The folders:**
   - **DSM:** `sh -c 'ls -d /volume[0-9]*/docker 2>/dev/null'`.
     - The first path in order is `share`, and `dir` is `<share>/bookeeper`.
     - With no line, both are `None`.
   - **Debian:** `share` is `None`. `dir` is `/opt/bookeeper` for uid 0, otherwise `<home>/bookeeper`.
7. **`sudo`:** `home_sudo(host, uid, &docker)`.

**`home_sudo`:**

- uid 0: `Root`.
- Otherwise `sudo -n -l <docker>` (the program is `sudo`, not marked):
  - exit 0: `Rule`;
  - stderr with `a password is required`: `NeedsRule`;
  - exit 127, or stderr with `may not run sudo` or `not in the sudoers`: `NoSudo`;
  - anything else: `NeedsRule`.

**`policy_for`:**

- `Root`: `HostPolicy { sudo: Never, docker: Some(docker) }`;
- every other value: `HostPolicy { sudo: DockerOnly, docker: Some(docker) }`.

**`rule_text`:** the user must match `^[A-Za-z0-9._-]+$`, and `docker` must be an absolute path with no spaces. Otherwise `invalid_input`. The text, line for line:

```
# Scritto da Bookeeper Admin: solo Docker, senza password.
<user> ALL=(root) NOPASSWD: <docker>
```

**`grant_docker_rule`:**

- The host passed in has the `Password` policy.
- Every command goes through `run_logged` with `OpKind::Permissions`.
- The steps are `StepId::SudoRule` running → done, or failed.

1. `write_file(RULE_TEMP, rule_text, 0o600)`. A relative path: in the user's home, without `sudo`.
2. `visudo -cf .bookeeper-admin-sudoers`, marked `sudo`. A failure is `sudo_rule_rejected`, with stderr as the detail.
3. `install -m 0440 -o root -g root .bookeeper-admin-sudoers /etc/sudoers.d/bookeeper-admin`, marked `sudo`. A failure is `command_failed`.
4. `rm -f .bookeeper-admin-sudoers`, not marked. It runs after a failure too, and its own failure is ignored.
5. `sudo -n -l <docker>`, not marked. Without exit 0: `sudo_rule_rejected`, with the detail `sudoers.d`.

A wrong password stops at step 2 with `sudo_password_wrong` (from `sudo_failure`).

**`container_manager_version`:** reads `/var/packages/ContainerManager/INFO` with `cat`, not marked. Returns the value of `version="…"`, or `None` when the file is missing.

**`version_at_least("24.0.2-1543", "24.0.2-1542")`:** compares the numbers separated by `.` and `-`, part by part.

**`check_outside`:**

- `net.health("https://<domain>", None)` with the usual certificate check, and `net.cert(domain, 443)`;
- `reachable` = the health answers;
- `certificate_valid` = `webpki_valid`;
- `version` = the one from the health.

**`images_dir`:**

- with `dir_writable`: `<layout.dir>/images`;
- otherwise:
  - DSM with `share`: `<share>/bookeeper-admin/images`;
  - everything else: `<home>/.bookeeper-admin/images`.

## §4 I controlli del server di casa: `install::home_checks`

`pub async fn home_checks(ctx: &InstallCtx<'_>, system: Result<HomeSystem, AdminError>) -> Result<Checks, AdminError>`

- The host has the policy of `policy_for(&system)`.
- `Checks.place` is `HomeServer`, `os` is `name`, and `can_install_docker` is `profile == Debian`.
- **With `Err(unsupported_system)`:** the result has a single item, `system`, as a problem with `params.name` = the detail.

The items, in this order (`params` in parentheses):

1. **`system`:**
   - `ok` (`name`);
   - `problem` when `!supported` (`name`, `needed`: `DSM 7.2.1` or `Debian 12, Ubuntu 22.04`).
2. **`arch`:** like the VPS (`uname -m`).
3. **`permissions`:**
   - `Root` and `Rule`: `ok` (`user`);
   - `NeedsRule`: `problem`, fix `grantSudo` (`user`);
   - `NoSudo`: `problem`, no fix (`user`, `reason: "noSudo"`).
4. **`docker`:**
   - **DSM** (`params.app: "containerManager"` always):
     - no `INFO`: `problem`, fix `installContainerManager` (`reason: "missing"`, `needed`);
     - a version below `CONTAINER_MANAGER_MIN`: the same fix (`reason: "old"`, `version`, `needed`);
     - permissions not `ok`: `unknown`;
     - `docker version --format {{.Server.Version}}` (sudo by policy): `ok` (`version`), or `problem` with the same fix (`reason: "off"`).
   - **Debian:**
     - `command -v docker` empty: `problem`, fix `installDockerSudo`, or `installDocker` for `Root`;
     - permissions not `ok`: `unknown`;
     - otherwise `docker version`: `ok` (`version`), or `problem` with no fix (`reason: "off"`).
5. **`compose`:**
   - with `docker` ok: `docker compose version --short` ≥ 2 gives `ok` (`version`);
   - otherwise `problem` with the same fix as `docker` (DSM `reason: "old"`);
   - with `docker` not ok: `unknown`.
6. **`folder`:**
   - DSM without `share`: `problem`, fix `createDockerShare`;
   - otherwise `sh -c 'test -w "$1"' sh <parent of dir>`:
     - `ok` (`dir`);
     - `problem` with no fix (`dir`, `reason: "notWritable"`).
7. **`port`:** 7842 on the server.
   - Run `ss -H -ltn`, not marked. If it exits 127, run `netstat -ltn`.
   - A line whose local address ends in `:7842` makes it busy: `problem`, fix `changePort` (`port`, `suggested`: the first free one from 7843).
   - Neither command works: `unknown`.
8. **`disk`:** `df -Pk <share or parent of dir>`, not marked. At least 2 GiB, like the VPS.
9. **`existing`:** the same rule as the VPS, on `dir`.
   - the marker means ours;
   - `adopt::scan` when `docker` is ok;
   - foreign entries in `dir`;
   - any of the last two: `problem`, fix `adopt`.

## §5 La disposizione e i file

### `layout_for`, for `HomeServer`

| Campo | Valore |
|---|---|
| `dir` | `system.dir` (`invalid_input` if it is `None`) |
| `project` | `bookeeper` |
| `service` | `server` |
| `image_ref` | `bookeeper-server:current` |
| `compose_file` | `<dir>/compose.yaml` |
| `env_file` | `Some(<dir>/.env)` |
| `caddy_service` | `Some("caddy")` only with `AddressChoice::Caddy` |
| `sudo` | `system.sudo != Root` |
| `marker` | `true` |

### `core/templates.rs`, line for line

```rust
/// The compose file of a server of the home: its own HTTPS, the library in `./data`, the user's ids.
pub fn compose_home_server(port: u16, uid: u32, gid: u32, public_url: Option<&str>) -> String
```

```yaml
# Scritto da Bookeeper Admin.
name: bookeeper
services:
  server:
    image: bookeeper-server:current
    user: "{uid}:{gid}"
    environment:
      BOOKEEPER_TLS: self
      BOOKEEPER_MDNS: "off"
      BOOKEEPER_PUBLIC_URL: {public_url}
      BOOKEEPER_GOOGLE_BOOKS_KEY: ${BOOKEEPER_GOOGLE_BOOKS_KEY:-}
    ports:
      - "{port}:7842"
    volumes:
      - ./data:/data
    restart: unless-stopped
    mem_limit: 256m
```

The `BOOKEEPER_PUBLIC_URL` line is there only with `Some`.

```rust
/// Caddy in front of a server of the home (Debian, «Anche da fuori casa»).
pub fn compose_caddy_home(domain: &str, caddy_image: &str, uid: u32, gid: u32) -> String
```

It is the text of `compose_caddy`, with `    user: "{uid}:{gid}"` after the `image:` line of `server`.

- **The marker:** `marker(id, "home")` for `Home`, and `marker(id, "caddy")` for `Caddy`.

### `prepare`, for `HomeServer`

1. `install -d -m 0750 <dir> <dir>/data <dir>/images`, **not** marked `sudo`. No `chown`.
2. `compose.yaml`, `Caddyfile` (only with Caddy), `.env` (0600, only if it is missing) and the marker, with `write_file`. With `DockerOnly` and `Never`, they go without `sudo`.
3. The guard on a folder without the marker is the same as today (`not_admin_managed`).

### The rest of the install, for `HomeServer`

- **The image:** `download_image` into `<dir>/images`.
- **The pin:** read with `compose exec … fingerprint`, as for `Local` (`install.rs` around line 1118).
- **The health:** `https://<lan_ip>:<port>` from this computer, with the pin, as for `Local`. With Caddy, `https://<domain>`, as on the VPS.

## §6 L'indirizzo e «fuori casa»

**`validate_address`:**

- `(Home{lan_ip, port, public_url}, Local)`: as today, and `public_url` must be `None`.
- `(Home{..}, HomeServer)`:
  - `lan_ip` is IPv4 and `port > 0`;
  - `public_url` is `None`, or a valid `https` URL (`valid_public_url`).
- `(Caddy{..}, HomeServer)`: as on the VPS. The Tauri command refuses it on DSM (`invalid_input`).

**`public_url_of`:** for `Home` with `Some(public_url)`, it is that URL.

**The install, for `Home` on `HomeServer`:** `compose_home_server(port, uid, gid, public_url)`.

## §7 Le operazioni

- **`adopt::scan`:**
  - on `HomeServer`, the code is the same, and the host's policy maps `docker`;
  - a compose file that cannot be read leaves `env_file: None`, it does not stop the scan;
  - `adopt_confirm` sets `env_file: None` when `sh -c 'test -w "$1"' sh <dir>` fails.
- **`update`:** the images folder is `home::images_dir(layout, system, writable)`, with `writable` from the same `test -w`. Everything else is unchanged.
- **`keys`:** the Google key on `HomeServer` works like the VPS. The files are written without `sudo` (by the policy). With `env_file: None`, it is «Questo server legge la chiave da un'altra parte», as today.
- **`uninstall`, on `HomeServer`:**
  1. `compose down` and the image removal, as on the VPS;
  2. with `delete_data`, `rm -rf <dir>` (not marked), only when `dir == system.dir` and the marker is ours;
  3. otherwise `not_admin_managed`.
- **`probe` and `status`, on `HomeServer`:**
  - SSH errors become `KeyRefused`, `HostKeyChanged` and `VpsDown`, as on the VPS;
  - the health uses the pin from this computer, as for `Local`, with no loopback `curl`;
  - `docker version` fails with the daemon off: `ProblemId::DockerOffHome` (tone warn, action `Recheck`), never `StartDocker`;
  - a `sudo_rule_missing` from any `docker` command: `ProblemId::SudoRuleMissing` (tone warn, action `RestoreSudo`), with `params.user`.
- **What stays as it is:** today, `DockerOff` on a VPS gives `StartDocker`. That stays (§0). It is in the backlog.

## §8 I comandi Tauri

- **`install_start(place, name, vps)`:**
  - accepts `homeServer`;
  - `vps` is required (address, port, user not empty), and there is no limit on how many;
  - the first step is `access`.
- **`vps_connect`, `vps_trust_host_key` and `ssh_public_key`:** accept `homeServer`.
  - For `homeServer`, the refusal `not_root` (`probe_sudo`) does not apply.
  - **After the key connection:** `home::detect(&host)`.
    - With `Ok(system)`: `record.home = Some(system)`, and the pooled connection gets `policy_for`.
    - With `unsupported_system`: `record.home = None`, and the access is done anyway.
  - **With a password, before `install_public_key`:**
    1. `sh -c 'test -d "$HOME"'` fails: `home_missing`.
    2. Otherwise, on DSM only, `sh -c 'chmod go-w "$HOME"'`.
- **`HostPool::host` and `open`:** `homeServer` uses SSH like `vps`. The policy is `policy_for(record.home)` (`Marked` when `home` is `None`), not `probe_sudo`.
- **`install_checks`:** for `homeServer`, `home::detect(host)`, then `install::home_checks`. A successful `detect` updates `record.home`.
- **`home_address(id) -> String`:**
  - `tokio::net::lookup_host((vps.host, vps.port))`, the first IPv4;
  - none: `invalid_input`.
- **`home_grant_sudo(id, password) -> OpOutcome`:**
  1. A new SSH connection with the key, outside the pool, with the `Password(password)` policy and `docker` from `record.home`.
  2. `grant_docker_rule`, then close it.
  3. `home_sudo` on the pooled connection; `record.home.sudo = Rule`; the pool gets `policy_for`.
  4. Diary entry `sudoGranted`.
- **`home_install_docker(id, password) -> OpOutcome`** (Debian only, otherwise `invalid_input`):
  1. The same new connection with `Password`.
  2. `install::install_docker`, with today's steps: its commands are marked `sudo`, so they go with `sudo -S`.
  3. `record.home` is detected again (`docker` path), then `grant_docker_rule`.
  4. As step 3 of `home_grant_sudo`.
- **`home_check_outside(id, domain) -> OutsideCheck`:** `home::check_outside`.
- **`install_set_address`:** on DSM, a `Caddy` choice is `invalid_input`.
- **`install_run`, the operations, the logs, the keys and the people:** they go through the pool, with the policy.
- **`docker_start`:** never for `homeServer` (`invalid_input`).
- **`ui/bridge/tauri.ts`** maps the four new methods to `home_address`, `home_grant_sudo`, `home_install_docker` and `home_check_outside`, with `{ id, password }` and `{ id, domain }`.
- Every new command is registered in `tauri/lib.rs`.

## §9 L'interfaccia

### Passi

- `installSteps('homeServer')` and the connect steps are the VPS ones.

### «Dove» (`ui/install/WhereStep.tsx`)

- A third card, after the other two:
  - `ainstall.where.homeServer.title` «Su un server di casa»;
  - `.text` «Un NAS o un piccolo computer sempre acceso, in casa. Lo raggiungo con SSH.»
- **The fields are the VPS ones, with these differences:**
  - the user field is empty by default;
  - the label is `ainstall.where.homeUser` «Utente»;
  - the hint is `ainstall.where.homeUserHint` «Su un Synology, un amministratore di DSM. Su un Raspberry Pi, il tuo utente.»;
  - the address label is `ainstall.where.homeHost` «Indirizzo del server», with the hint `ainstall.where.homeHostHint` «Il nome o l'indirizzo sulla rete di casa, come 192.168.1.20.».
- The default name is `ainstall.where.nameHomeServer` «Il server di casa».

### Titles that depend on the place

- `ainstall.layout.homeServer` «Su un server di casa»;
- `ainstall.layout.homeServerAt` «Su un server di casa · {host}»;
- `ainstall.checks.title.homeServer` «Controllo il server di casa»;
- `ainstall.checks.sentence.homeServer` «Servono un sistema supportato, Docker, il permesso per Docker, una cartella e un po' di spazio.»;
- `ainstall.run.title.homeServer` «Installo Bookeeper sul server di casa»;
- `ainstall.connect.where.homeServer` «il server di casa».
- Every other key built from the place gets its `homeServer` version, with the same meaning as `vps` but «server di casa» in place of «VPS».

### Accesso

- On `homeServer`:
  - `ainstall.access.sentenceHome` «Mi serve un accesso per preparare il server. Con la password è più semplice: la uso una volta, per mettere la chiave di questo computer. Non la salvo.»;
  - «Con la password» comes first;
  - the «Con la chiave di questo computer» card uses `ainstall.access.thisKey.textHome` «Ti mostro la chiave pubblica: aggiungila in ~/.ssh/authorized_keys del tuo utente sul server.».
- **The error `home_missing`:** `admin.errors.home_missing` «Il tuo utente non ha una cartella home sul server. Su Synology attiva il servizio Home utente (Pannello di controllo › Utente e gruppo › Avanzate), poi riprova.»

### Controlli (`ui/install/ChecksStep.tsx`)

- **The new names:**
  - `ainstall.checks.name.permissions` «Permessi per Docker»;
  - `ainstall.checks.name.folder` «Cartella»;
  - `ainstall.checks.name.containerManager` «Container Manager», used for `docker` when `params.app` is `containerManager`.
- **The values:**
  - `ainstall.checks.value.permissions` `{ ok: "ci sono", problem: "servono", unknown: "non so" }`;
  - `ainstall.checks.value.folder` `{ ok: "{dir}", problem: "manca", unknown: "non so" }`.
- **The main box:** the first problem with a fix, in this priority order:
  1. `adopt`;
  2. `installDockerSudo`;
  3. `grantSudo`;
  4. then the order of today.
- **`grantSudo`:**
  - title `ainstall.checks.fix.grantSudo.title` «Serve il permesso per Docker»;
  - text `.text` «Mi serve la password di {user} una volta, per una regola che vale solo per Docker. Non la salvo.»;
  - a password field, `.label` «Password di {user}»;
  - the button `.action` «Dai il permesso», and `.running` «Metto il permesso…» while it runs;
  - it calls `homeGrantSudo`, empties the field, and runs the checks again;
  - `sudo_password_wrong` shows `.wrong` «La password non è giusta. Riprova.»;
  - `sudo_rule_rejected` shows `.rejected` «Il sistema non accetta la regola. Nei dettagli tecnici c'è il perché.»;
  - `TechDetails` with the lines of the operation.
- **`installDockerSudo`:**
  - title «Docker non c'è sul server»;
  - text «Lo installo dal deposito ufficiale di Docker, poi metto il permesso per Docker. Mi serve la password di {user} una volta. Non la salvo.»;
  - the password field as above;
  - the button «Installa Docker e dai il permesso», and «Installo Docker…» while it runs;
  - it calls `homeInstallDocker`, with the same errors and `TechDetails`.
- **`installContainerManager`:**
  - title «Serve Container Manager»;
  - the text depends on `reason`:
    - `missing`: «Su Synology, Docker si chiama Container Manager. In DSM apri Centro pacchetti, cerca Container Manager e installalo. Poi torna qui.»;
    - `old`: «Container Manager è troppo vecchio: serve la versione {needed} o più recente. In DSM apri Centro pacchetti e aggiornalo. Poi torna qui.»;
    - `off`: «Container Manager è fermo. In DSM apri Centro pacchetti › Container Manager e avvialo. Poi torna qui.»;
  - the button «Ricontrolla».
- **`createDockerShare`:**
  - title «Serve la cartella condivisa docker»;
  - text «Di solito la crea Container Manager. Altrimenti in DSM apri Pannello di controllo › Cartella condivisa › Crea e chiamala docker. Poi torna qui.»;
  - the button «Ricontrolla».
- **A `system` problem on `homeServer`:**
  - title `ainstall.checks.fix.unsupportedHome.title` «Questo sistema non è ancora supportato»;
  - text «Per ora so lavorare su Synology DSM 7.2.1 o più recente, e su Debian 12 e 13, Ubuntu 22.04 e 24.04 e Raspberry Pi OS a 64 bit.»
- **`permissions` with `reason: "noSudo"`:**
  - title «L'utente {user} non può usare sudo»;
  - text «Collegati con un amministratore del server.»
- **`folder` with `reason: "notWritable"`:**
  - title «Non posso scrivere in {dir}»;
  - text «Collegati con un utente che può scrivere in quella cartella.»

### Indirizzo (`ui/install/AddressStep.tsx`)

On `homeServer`:

- **The sentence:** `ainstall.address.sentence.homeServer` «In casa le app usano l'indirizzo del server sulla rete di casa, con il suo HTTPS. Fuori casa è un passo in più, facoltativo.»
- **«In casa»** is always chosen:
  - the address comes from `homeAddress(id)`, read-only;
  - the port field is the «Su questo computer» one, 7842 by default, or `suggested` from the checks.
- **A disclosure,** `ainstall.address.outside.toggle` «Anche da fuori casa (facoltativo)»:
  - **DSM:**
    1. `outside.dsm.step1` «In DSM apri Pannello di controllo › Portale di accesso › Avanzate › Proxy inverso › Crea.»
    2. `step2` «Origine: HTTPS · {domain} · 443. Destinazione: HTTPS · localhost · {port}.»
    3. `step3` «In Sicurezza › Certificato assegna a {domain} un certificato Let's Encrypt.»
    - The field `outside.dsm.domain` «Dominio», with the hint `outside.dsm.hint` «Anche un indirizzo gratuito di Synology, come libri.nome.synology.me.»
    - The button `outside.dsm.check` «Controlla» (`homeCheckOutside`), and «Controllo…» while it runs.
    - **The verdict:**
      - `outside.dsm.ok` «Da fuori casa risponde Bookeeper {version}, con un certificato valido.»;
      - `outside.dsm.noAnswer` «Il dominio non risponde ancora. Controlla il proxy inverso e il certificato in DSM.»;
      - `outside.dsm.badCert` «Il dominio risponde, ma il certificato non è valido.»
    - With `ok`, «Continua» saves `Home{ lanIp, port, publicUrl: "https://<domain>" }`. Without the domain, `Home{ lanIp, port }`. A domain written but not checked blocks «Continua».
  - **Debian:**
    - the VPS Caddy choice: domain and email, with today's domain check;
    - plus the text `outside.debian.text` «Il router di casa deve inoltrare le porte 80 e 443 a questo server, e il dominio deve puntare all'indirizzo pubblico di casa.»;
    - the choice saves `Caddy{ domain, email }`.

### Run, Done, the list and the server

- **«Installazione»:** shows `record.home.dir` (`ainstall.run.folder` «Cartella: {dir}»), not «/opt/bookeeper».
- **«Fatto»:** as for «Su questo computer» (address, verification phrase). With `publicUrl`, the app address is the domain.
- **The list:**
  - `alist.placeHomeServer` «Server di casa · {host}»;
  - the icon `home`: add `home: House` to `packages/ui/src/base/Icon.tsx`, and `'home'` to `REQUIRED` in `Icon.test.tsx`;
  - the SSH fact as on the VPS;
  - `FirstRun` mentions the third option: `alist.firstRun.homeServer` «Su un server di casa: un NAS o un Raspberry Pi».
- **The server:**
  - the header shows «Server di casa · {host}»;
  - `AccessArea` treats `homeServer` like `vps` (SSH key, rotation, reinstall with the password), and adds the line «Permessi per Docker: {state}» from `record.home.sudo`;
  - `ServerSettingsArea`, when removing the data: `aserver.settings.deleteDataHome` «Toglie anche la cartella {dir}, con la libreria.»
- **The problem `sudoRuleMissing`:**
  - `admin.problems.sudoRuleMissing.title` «Il permesso per Docker non c'è più»;
  - `.text` «Forse un aggiornamento del sistema l'ha tolto. Mi serve di nuovo la password di {user} per rimetterlo.»;
  - the action `admin.actions.restoreSudo` «Rimetti il permesso» opens a dialog:
    - title «Rimettere il permesso per Docker?»;
    - the password field «Password di {user}»;
    - the button «Rimetti il permesso»;
    - it calls `homeGrantSudo`, with the same errors as the checks.
- **`dockerOffHome`:**
  - title «Docker è fermo sul server di casa»;
  - text DSM «In DSM apri Centro pacchetti › Container Manager e avvialo.», Debian «Avvialo sul server, poi ricontrolla.»;
  - the action `recheck`.
- **`startDocker`** (`ui/kit/actions.ts`) is never offered for `homeServer`.

### Mock (`ui/bridge/mock.ts`, `ui/bridge/scenarios/`)

- `homeServer` support in the mock: `homeAddress` gives `192.168.1.20`, and the other three methods follow the data of the scenario.
- **Scenarios:**

| Scenario | Cosa mostra |
|---|---|
| `home-checks-dsm` | DSM, `permissions` needsRule with `grantSudo` |
| `home-checks-cm` | DSM without Container Manager |
| `home-checks-debian` | Debian without Docker, `installDockerSudo` |
| `home-address` | the address with the DSM disclosure |
| `home-overview` | a server of the home with `sudoRuleMissing` |

## §10 I test (minimo per task)

- **`home-model`:**
  - an old `ServerRecord` and an old `AddressChoice::Home` (2.6.2) read back;
  - the round trips of the new shapes;
  - `compose_home_server` with and without `public_url`, and `compose_caddy_home`, line for line;
  - `marker(id, "home")`.
- **`home-host-policy`:**
  - `render` in the four modes:
    - `DockerOnly` with an unmarked `docker` gives `sudo -n /usr/local/bin/docker …`;
    - `DockerOnly` with a marked `curl` gives `curl …` without sudo;
    - `Password` puts the password on stdin and never in the line;
  - `sudo_failure`;
  - `write_file` in `DockerOnly` without `sudo`;
  - `FakeHost` with the default policy keeps today's lines (the existing tests stay green).
- **`home-profile`:**
  - `detect` on DSM 7.2.1, DSM 7.1 (`supported: false`), Debian 12 + `/etc/rpi-issue`, Ubuntu 24.04, Debian 11 (`supported: false`), and an unknown system (`unsupported_system`);
  - the folders (DSM with and without `share`, Debian user and root);
  - `home_sudo` in its four results;
  - `rule_text` (it refuses bad users);
  - `grant_docker_rule`:
    - the exact sequence of commands and the password on stdin;
    - `sudo_password_wrong`;
    - `sudo_rule_rejected` from `visudo` and from the final check;
    - the temporary file removed after a failure;
  - `version_at_least`; `images_dir`.
- **`home-install`:**
  - `home_checks` on DSM: all ok, `grantSudo`, Container Manager missing/old/off, no shared folder, port busy, Bookeeper present;
  - `home_checks` on Debian: without Docker (`installDockerSudo`; `installDocker` for root);
  - a complete install on DSM, with the exact commands:
    - `install -d` without sudo;
    - `sudo -n /usr/local/bin/docker load`;
    - the compose file with `user:` and `./data`;
  - `validate_address` for `HomeServer`.
- **`home-ops`:**
  - `adopt` with an unreadable compose file;
  - `update` with a folder that is not writable (images in `share/bookeeper-admin/images`);
  - `uninstall` with `delete_data` (`rm -rf` without sudo, only on our folder);
  - `probe`/`status`: `SudoRuleMissing` with `RestoreSudo`, and `DockerOffHome`, never `StartDocker`.
- **`home-native`:**
  - `install_start` for `homeServer`;
  - access with a password: `chmod go-w` on DSM, and `home_missing`;
  - `home_grant_sudo`: the password never appears in the technical lines or in the record (search the store);
  - the pooled policy after the grant; `home_address`.
- **`home-ui-install`:**
  - the third card and its fields;
  - the priority of the boxes;
  - `grantSudo` calls `homeGrantSudo` and empties the field; `sudo_password_wrong`;
  - Container Manager in its three `reason`s;
  - the address with the DSM disclosure: a domain not checked blocks «Continua»; an ok check saves `publicUrl`;
  - the run shows the folder.
- **`home-ui-server`:**
  - the card and the header «Server di casa · host»;
  - `sudoRuleMissing` → the dialog → `homeGrantSudo`;
  - `dockerOffHome` without `startDocker`;
  - the uninstall text with the folder.
