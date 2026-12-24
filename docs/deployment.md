# Deployment

This guide owns container builds, CI image delivery and private runtime operations.
Read [privacy and isolation](privacy.md) before using real data. Application and
portability behavior is defined in the [feature specs](specs/README.md).

## Local container build

Requirements: Docker Engine with the Compose and Buildx plugins. Check:

```sh
docker version
docker compose version
docker buildx version
```

Install the engine and its plugins using the
[official distribution instructions](https://docs.docker.com/engine/install/).
Keep the engine and plugins on the same package source.

From the repository root:

```sh
docker compose build
docker compose run --rm coinz create-user alex
docker compose up -d
```

The user-creation command prompts for a password and confirmation (12–128
characters). Replace `alex` with your username. There are no default credentials or public
registration. Open [http://localhost:3000](http://localhost:3000) and log in.
Use that exact hostname: the configured origin is `http://localhost:3000`.

```sh
docker compose ps
docker compose logs -f coinz
docker compose down
```

The supplied [compose.yaml](../compose.yaml) binds the app to loopback. SQLite lives
in the `coinz-data` named volume mounted at `/data`, independently of the container.
`docker compose down` preserves it. Adding `--volumes` removes its data.
Native development uses a separate database; see [development](development.md).

To update after source changes, run `docker compose up -d --build`. Migrations run
on startup. Back up first. Use the [upgrade procedure](#updates-and-recovery) for
any installation with data you want to keep.

## GitHub checks and dev images

[The workflow](../.github/workflows/dev.yml) runs `make check` for pull requests
targeting `dev` or `main` and pushes to either branch, using the pinned
Rust/Node/pnpm versions and Chromium with its system dependencies. Failed browser
journeys retain synthetic traces/screenshots as GitHub artifacts for seven days. Other branches and release
tags do not publish images. Browser failures remain blocking on both branches.

To block
untested changes before they reach `main`, configure a GitHub branch protection
rule requiring pull requests and the **Full checks** status, and disallow bypass
if the restriction should also apply to administrators. A workflow by itself
reports failures after a direct push; it does not prevent that push. These
repository settings are separate from the workflow; inspect them in GitHub to
confirm the active policy. See [GitHub's protected branch documentation](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches).

After successful checks on a `dev` or `main` push, native GitHub-hosted x86 and ARM runners
build `linux/amd64` and `linux/arm64` images. Both use the static frontend that
passed browser checks in the same workflow run. A local Docker build generates
its own frontend. Each image must start against a fresh
disposable database, serve the API and static UI, create a synthetic user,
sign in and record a €12.34 expense. Docker stops the container with a five-second
timeout. The check requires exit code zero and verifies that the single-writer
database has no remaining WAL or shared-memory file before reopening it. After restart it signs in with a new
cookie jar and checks the same entry ID, date, description, amount and net. The smoke test uses no network and cleans up its container
and anonymous data volume. Both images must pass before the combined image publishes. Development pushes produce these tags:

- `ghcr.io/<owner>/<repository>:dev` follows the latest successful run.
- `ghcr.io/<owner>/<repository>:sha-<full-commit-sha>` identifies the checked commit.

If the registry reports `unknown blob`, CI retries the same smoke-tested image
after 10 seconds and then 30 seconds. Other push failures stop immediately.
Architecture-specific `sha-<full-commit-sha>-amd64`/`-arm64` tags are staging images;
one can exist even if the other architecture fails. Use the combined image for
deployment. The publish job summary includes its registry digest. Pin that digest
for a reproducible deployment; tags can move when a workflow is rerun. Stable tags follow the [release procedure](#stable-release-procedure). Docker picks the matching architecture when
pulling the combined image; a Raspberry Pi needs a 64-bit OS for `linux/arm64`.

The workflow publishes to GitHub Container Registry using its `GITHUB_TOKEN`,
with package-write permission restricted to image jobs. Repository/organization
policy must allow those permissions and the referenced actions. Existing packages
must grant this repository Actions access. Package visibility is managed in
GitHub; private images require separate read credentials on the deployment host.
No runtime credentials or deployment network access belong in CI.

Deployment remains an explicit owner action in the separate private runtime.
Its Compose configuration should select `image: ghcr.io/<owner>/<repository>@sha256:<digest>`
instead of building from source, retain its persistent `/data` volume, and set its
actual origin/secure-cookie settings as described under [private runtime](#private-runtime).
CI neither updates the private instance nor reads its data. Check responsiveness during ordinary use on the target host.

The workflow definition describes intended checks and publishing. Verify that the
run for your selected commit actually completed and published its combined image.

### Stable release procedure

1. Prepare one release per merge to `main`. Update the package versions in
   [Cargo.toml](../backend/Cargo.toml) and [package.json](../frontend/package.json),
   refresh Cargo.lock with `cargo check --offline` using cached dependencies,
   and put a nonempty `## vX.Y.Z` section first in the [changelog](../CHANGELOG.md).
   Include migration and rollback requirements. Run `make check`. Quickcheck
   verifies agreement. Pull requests into main and main pushes also require a
   strictly higher numeric version than the base commit. Settings shows the
   frontend version and first 12 commit characters in CI, or “local build”.
2. Require reviewed changes and Full checks on main. Allow both native runner
   types, artifact exchange, GHCR read/write and the release job's contents
   write permission for annotated tags and GitHub Releases. Allow creation of
   release tags while protecting them from update and deletion. Restrict package
   writers to this workflow. Confirm these policies before the first merge.
3. After merge, check both smoke jobs and the stable job. It assembles a unique
   candidate index, checks the two Linux platforms and reserves the version
   with a create-only annotated Git tag containing the repository and digest.
   It copies that exact index to the version tag, verifies the digest, creates
   the GitHub Release from the changelog with the Compose pin, then updates
   `latest` last. The workflow never starts a deployment.
4. Copy the full pin from the release into the private Compose service. For
   example, replace the placeholders below with the lowercase repository and
   the **combined** digest, then follow the [upgrade checklist](#upgrade-checklist).

   ```yaml
   services:
     coinz:
       image: ghcr.io/<owner>/<repository>:v0.2.0@sha256:<64-hex-digits>
   ```

Main runs serialize without cancelling a running release. Wait for success
before merging another version. A superseded main commit cannot start promotion
or advance latest after the head check. Registry and GitHub writes are separate
operations. Staging tags or a reservation may survive failure. Rerun the same
commit while it is still main, retaining the staged digest. A retry uses the
reserved index even if a rebuild differs. If artifacts have expired, rerun all
jobs. A conflicting tag, release, missing reserved index or permission failure
needs investigation. Never delete or repoint a released version to force a
retry. Use a higher version for corrections.

GHCR tags are mutable. The pre-write check cannot atomically exclude another
registry writer, and external tag edits can bypass Actions concurrency.
Verify the digest against the Git annotation and release before deployment.
Keep referenced manifests and rollback images when pruning staging builds.
See GitHub's [tag API](https://docs.github.com/en/rest/git/tags),
[release API](https://docs.github.com/en/rest/releases/releases) and
[container registry guide](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry).

### CI timing and caches

Full checks reuse the same Rust cache key across changes that leave the backend
inputs unchanged. The cache matches the runner OS and architecture, toolchain,
manifests, and lockfile before falling back to an earlier backend revision. CI
installs only the headless Chromium shell and its system dependencies. The pnpm
store is uncached because the measured package install took about four seconds.
Each image builder has a separate BuildKit cache for compiled Rust dependencies.
Source edits rebuild the app against those dependencies. Cargo manifest, lockfile,
or toolchain changes invalidate the dependency layer.

The initial [PR reference][ci-pr-baseline] used 4m 41s of runner time and took
4m 44s elapsed. The [dev push reference][ci-dev-baseline] used 12m 07s across
Full checks (4m 19s), arm64 (3m 25s), amd64 (4m 02s), and publishing (21s).
It took 8m 48s elapsed. Rust cache restore and save took 17s and 9s on the PR,
and 10s and 6s on the push. Full Chromium setup took 34s and 41s respectively,
including system packages. The two image jobs imported their BuildKit caches.
They spent about 5.6s (arm64) and 3.2s (amd64) building the frontend, plus package
setup, and recompiled Rust dependencies after backend source changes.
The checked frontend compressed to about 112 KiB in a local archive test.
GitHub upload and download timings determine the net savings from reuse.

These are historical references from PR #15 and its merge, which included frontend
and backend changes. To measure warm performance, compare frontend-only and
backend-only changes separately on both PRs and `dev` pushes. Sum the durations of
the jobs that ran for total runner time and use workflow start through the final
job completion for elapsed time. Include the frontend upload and both downloads
when comparing transfer costs with avoided image rebuilds. Record a cold-cache
run separately, and check that source changes reuse the dependency layer while
lockfile and toolchain changes rebuild it. [Issue #17][ci-timing-issue] tracks
the timing comparisons and the 20% warm `dev` runner-time target. The owner
performs `dev` merges and pushes.

[ci-pr-baseline]: https://github.com/PaulBliemegger/coinz/actions/runs/45508167960
[ci-dev-baseline]: https://github.com/PaulBliemegger/coinz/actions/runs/45509095765
[ci-timing-issue]: https://github.com/PaulBliemegger/coinz/issues/17

## Configuration

Pass these environment variables directly to the process, or in Compose's
`environment` section. The backend does not automatically load `.env` files.

| Variable | Native default | Purpose |
| --- | --- | --- |
| `COINZ_DATA_DIR` | `data` | SQLite directory; Compose uses `/data` |
| `COINZ_BIND` | `127.0.0.1:3000` | Listener; container uses `0.0.0.0:3000` |
| `COINZ_ORIGIN` | `http://localhost:3000` | Exact browser origin for write requests |
| `COINZ_STATIC_DIR` | `frontend/build` | Built frontend; container uses `/app/frontend` |
| `COINZ_COOKIE_SECURE` | `false` | Set `true` when accessed through HTTPS |
| `RUST_LOG` | `coinz=info` | [Coinz logging filter](#logs-and-request-failures) |

Passwords can also be supplied via stdin using `create-user USER --password-stdin`.
Use that with a password manager or secret source; avoid putting passwords in
command arguments or shell history.

## Logs and request failures

Coinz writes to container stdout. In `docker compose logs -f coinz`,
look for startup and readiness at `INFO`, and `HTTP request failed` at `ERROR`
for 5xx responses. Each failed request has one event with the HTTP method,
matched route template, response status, elapsed milliseconds, and a safe error
category such as `database`. Paths without a matched template use `unmatched`.
Startup failures include the failed stage, such as `database_init` or `listener_bind`.

Successful requests, routine 4xx responses and successful health probes are
quiet by default. To see their status and timing while investigating an issue,
set `RUST_LOG: coinz=debug` in the Compose `environment` section and recreate the
container with `docker compose up -d coinz`. Remove the override and recreate it
again when finished. Coinz keeps the same fields at every verbosity. Dependency
diagnostics are suppressed because they can include private request or database
details. Request logs omit query strings, raw paths, bodies, credentials, cookies,
tokens and financial data.

If the failure occurs before a request reaches Coinz, investigate it in the
reverse proxy or client. A 5xx response generated there may have no corresponding
Coinz event.

## Graceful shutdown

The image runs `/app/coinz serve` directly as PID 1. Docker sends SIGTERM to
that process. SIGTERM and Ctrl-C both tell Axum to stop accepting connections
and finish active requests. Coinz then closes its SQLite pool and logs
`coinz stopped, SQLite pool closed` at INFO before exiting with status zero.
A stalled request can still exhaust Docker's grace period.

For a scheduled backup, pause incoming traffic and stop all other writers,
including CLI jobs. For example, run `docker compose stop --timeout 45 coinz`
and check `docker compose ps -a coinz` for exit code zero before copying the
[whole volume](#updates-and-recovery). A successful stop command alone can hide
a forced kill. On a nonzero exit, fail the backup preparation and investigate.
Restart the service even if the backup fails.

Older images may handle only Ctrl-C. Check the image digest and
[upgrade compatibility](#updates-and-recovery) before changing versions.

## Private runtime

In the private Compose override, set `restart: unless-stopped` for the
service and enable Docker at boot. Test a host reboot and verify the same
persistent volume is mounted. A restart policy cannot repair an unhealthy
running container. Monitor health and disk capacity separately.

Keep the live SQLite database on the application's local disk. Use remote
storage for completed backups. See [SQLite over a network](https://www.sqlite.org/useovernet.html).
Place an HTTPS reverse proxy in front of the app, set `COINZ_ORIGIN` to its actual
browser origin, and set `COINZ_COOKIE_SECURE=true`. Adjust Compose networking so
that proxy can reach the container; the supplied port mapping is loopback-only.
The origin and cookie settings must match how you access the app.

Keep deployment overrides, host details, backup schedules and restore records
in a separate private operations repository or runbook. Store credentials and
recovery keys in a secret store. See [privacy and isolation](privacy.md).

## Local password reset

An operator with write access to the private data volume can run
`docker compose run --rm coinz reset-password alex` using the pinned deployment
image, or `coinz --data-dir /path/to/data reset-password alex` for native use.
Use the same application version as the service because CLI startup also runs
migrations. Confirm the username and data directory first. Enter the new password
twice at the hidden prompt. For automation, `--password-stdin` reads from a
protected input stream. Never put passwords in arguments, command history or logs.
All sessions for that login are invalidated. Sign in again with the new password.
There is no public recovery endpoint.

## Local account administration

Use the same pinned image and private data volume as the service. CLI startup
runs migrations. Check the directory and username, and verify a restorable
[backup](#updates-and-recovery) first. Use [password reset](#local-password-reset)
for a forgotten password. The following commands are separate operations.

| Command | Effect |
| --- | --- |
| `docker compose run --rm coinz list-users` | List local usernames alphabetically. |
| `docker compose run --rm coinz reset-user alex` | Permanently clear Alex’s data and setup, including currency selection. The existing password still works. Setup starts with unlocked EUR. |
| `docker compose run --rm coinz delete-user alex` | Permanently remove Alex’s login and data. |

For a native installation use `coinz --data-dir /path/to/data` in place of
`docker compose run --rm coinz`. Review the counts and operation, then type
the exact displayed username to proceed. Enter alone cancels. If the account
changed, review a new preview. There is no force option. Neither command
creates a backup or removes external copies. See [account behavior](specs/manual-ledger.md#local-account-administration).

## Upgrade checklist

1. Record the running image digest and confirm the installed schema has a
   supported upgrade path. Take a [full backup](#updates-and-recovery) before
   starting a new image or CLI command against existing data.
2. Schedule regular backups on the host. Stop all writers for a consistent
   local copy, restart the service even on copy failure, then transfer completed
   snapshots to separate storage. Verify the destination, encrypt backups, limit
   access and alert on missed runs. Retain multiple generations and preserve a
   verified recovery point before pruning.
3. Restore a backup to a separate, isolated volume using its matching image.
   Verify login, entry counts, totals, an import batch and a budget link where
   present. Rehearse the upgrade on that copy before touching the original.
   Keep the original volume and pre-upgrade backup available for rollback.
4. Pin the checked image digest for the host architecture. Verify persistent
   storage, HTTPS, origin and secure cookies in the [private runtime](#private-runtime).
   Configure automatic startup after reboot, bounded logs and disk-space alerts.
5. On a disposable synthetic installation, test login, import, reports and exports.
   Confirm the same user and entry survive recreation and a host reboot. Check
   first requests after startup and idle time through the intended proxy.
6. After the private upgrade, verify the same records and the next scheduled
   backup. Keep the result and restore date in the private operations record.

The host handles scheduling and whole-installation recovery. A [Coinz account backup](specs/data-portability.md#account-backup)
can replace one user's data. It omits credentials and cannot recover an installation. CI publishes images without deploying them.

## Updates and recovery

**v0.2.0 requires a new volume for all pre-squash installations.** This includes
v0.1.0, dev `281dd86` and earlier builds labeled v0.2.0 with six migrations.
Identify the build by digest and migration history. Follow the
[clean database procedure](#upgrades-that-require-a-clean-database) below.
Never edit SQLx checksums, remove migration records or reset the original volume.

For a new installation, start with an empty volume and use
[create-user](#local-container-build). Once on the definitive baseline, follow
the [upgrade checklist](#upgrade-checklist) for compatible releases. Server
and CLI startup apply new incremental migrations to the existing volume.

For a database backup, stop all coinz processes that use the database and
copy the complete data directory/volume, including any SQLite WAL sidecars. Keep
the backup private and record the matching image tag or digest. For rollback,
restore into an empty data volume with ownership writable by UID/GID `10001:10001`,
then start the matching app version. Test that restore before relying on the backup.

### Upgrades that require a clean database

1. Stop other writes. Verify a full backup with the matching old image and
   retain the original volume. Use that build to export each account privately.
   If available, prefer a compatible [account backup](specs/data-portability.md#account-backup)
   for import history, transfer marks and refund links. For `281dd86`, use
   **Settings → Your data → Export settings** (JSON) and **Export all entries**
   (CSV) without intervening edits. Check [what survives](specs/data-portability.md#moving-from-dev-281dd86).
   If a required export is unavailable, keep the old installation until a
   recovery path has been verified.
2. Start the new image with a separate empty volume and create each login.
   Select the matching currency before restoring anything. Use EUR for legacy
   files without a currency. No conversion takes place.
3. Preview and restore the account backup if using one. For the two-file path,
   restore Settings JSON into the empty account first, then review and commit
   the complete Entry CSV. Do not select starters or enter data beforehand.
4. Before switching over compare counts and monthly totals, assigned categories
   and labels (including archived items), source identities, rules, profiles,
   budgets and receipt links. Resolve any outstanding receipts. For a full
   account backup also check import history and transfer/refund treatment.
   If verification fails, stop the new service and return to the matching old
   image and untouched volume. Changes made only on the new volume will not
   appear there.
