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
docker compose run --rm coinz create-user wabo
docker compose up -d
```

The user-creation command prompts for a password and confirmation (12–128
characters). Choose your own username; there are no default credentials or public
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
on startup. Before v1.0, schema compatibility across development changes is not
guaranteed; take a backup before updating data you want to keep.

## GitHub checks and dev images

[The workflow](../.github/workflows/dev.yml) runs `make check` for pull requests
targeting `dev` or `main` and pushes to either branch, using the pinned
Rust/Node/pnpm versions and Chromium with its system dependencies. Failed browser
journeys retain synthetic traces/screenshots as GitHub artifacts for seven days. Other branches and release
tags do not publish images. Browser failures remain blocking on both branches.

`main` runs the same full checks without publishing images or deploying. To block
untested changes before they reach `main`, configure a GitHub branch protection
rule requiring pull requests and the **Full checks** status, and disallow bypass
if the restriction should also apply to administrators. A workflow by itself
reports failures after a direct push; it does not prevent that push. These
repository settings are separate from the workflow; inspect them in GitHub to
confirm the active policy. See [GitHub's protected branch documentation](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches).

After successful checks on a `dev` push, native GitHub-hosted x86 and ARM runners
build `linux/amd64` and `linux/arm64` images. Both use the static frontend that
passed browser checks in the same workflow run. A local Docker build generates
its own frontend. Each image must start against a fresh
disposable database, serve the API and static UI, create a synthetic user, and
restart successfully. The smoke test uses no network and cleans up its container
and anonymous data volume. Both images must pass before the combined tags publish:

- `ghcr.io/<owner>/<repository>:dev` follows the latest successful run.
- `ghcr.io/<owner>/<repository>:sha-<full-commit-sha>` identifies the checked commit.

Architecture-specific `sha-<full-commit-sha>-amd64`/`-arm64` tags are staging images;
one can exist even if the other architecture fails. Use the combined image for
deployment. The publish job summary includes its registry digest. Pin that digest
for a reproducible deployment; tags can move when a workflow is rerun. No `latest`
or release tag is published yet. Docker picks the matching architecture when
pulling the combined image; the Pi needs a 64-bit OS for `linux/arm64`.

The workflow publishes to GitHub Container Registry using its `GITHUB_TOKEN`,
with package-write permission restricted to image jobs. Repository/organization
policy must allow those permissions and the referenced actions. Existing packages
must grant this repository Actions access. Package visibility is managed in
GitHub; private images require separate read credentials on the deployment host.
No Pi credentials or deployment network access belong in CI.

Deployment remains an explicit owner action in the separate private runtime.
Its Compose configuration should select `image: ghcr.io/<owner>/<repository>@sha256:<digest>`
instead of building from source, retain its persistent `/data` volume, and set its
actual origin/secure-cookie settings as described under [private runtime](#private-runtime).
CI neither updates the private instance nor reads its data. Use Glances and normal manual workflows
for initial performance feedback; no load-test infrastructure is required.

The workflow definition describes intended checks and publishing. Verify that the
run for your selected commit actually completed and published its combined image.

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

Coinz writes to container stdout. In Dozzle or `docker compose logs -f coinz`,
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

## Private runtime

Keep the same image and a persistent SQLite directory on the Pi or homelab host's
local disk.
Place an HTTPS reverse proxy in front of the app, set `COINZ_ORIGIN` to its actual
browser origin, and set `COINZ_COOKIE_SECURE=true`. Adjust Compose networking so
that proxy can reach the container; the supplied port mapping is loopback-only.
The origin and cookie settings must match how you access the app.

The homelab repo can own deployment overrides and image selection, while this
repo owns application code and its Dockerfile. A sibling checkout or a separately
built image is sufficient initially; a Git submodule is not required.

## First Pi trial

The application has passed the owner-run local checks; deployment on the Pi and
its runtime performance remain unverified. CSV/settings portability and the clean
schema baseline are implemented. The remaining deployment slice is to prepare
the owner-controlled runtime configuration and execute this trial:

1. Confirm the Pi uses a 64-bit OS suitable for the published `linux/arm64` image.
2. Select the successful `dev` publish run and pin the combined image digest.
   Keep the private Compose configuration outside the agent-accessible checkout;
   use `image:` instead of the development configuration's `build:`.
3. Configure persistent `/data` storage and the intended access route, exact
   `COINZ_ORIGIN`, and cookie security. See [private runtime](#private-runtime).
4. Create a user, then test login, a synthetic entry/import, reports, settings/CSV
   downloads and a container restart. Confirm that the records survive restart.
5. Watch Glances during normal manual workflows. Record the image digest, Pi/OS,
   storage and observed responsiveness; heavy load tests are deferred.
6. After the synthetic smoke check, the owner can begin the private real-data
   trial and collect feedback. The development agent continues using synthetic
   fixtures only.

There is no automated deployment to the Pi, production image publishing from
`main`, or measured build/runtime performance target yet.

## Updates and recovery

New deployments on the v0.1.0 schema baseline start with an empty data volume.
Coinz creates and migrates SQLite automatically; create a login with `create-user`
as shown in [local container setup](#local-container-build). For a compatible
upgrade, back up the data, then start the new pinned image against the existing
volume. Coinz applies pending migrations at startup. The earlier development
migration history predates this baseline and requires a fresh database. Use the
[development reset procedure](development.md#development-schema-baseline-and-reset)
only for disposable local data.

For a database backup, stop all coinz processes that use the database and
copy the complete data directory/volume, including any SQLite WAL sidecars. Keep
the backup private and record the matching image tag or digest. For rollback,
restore into an empty data volume with ownership writable by UID/GID `10001:10001`,
then start the matching app version. Test that restore before relying on the backup.

### Upgrades that require a clean database

When a release requires a fresh database, its upgrade notes should identify which
earlier versions are affected and which Settings JSON and Entry CSV exports the
target can read. A breaking file format change needs a documented conversion path
verified on a synthetic round trip before the release recommends export and restore.
Coinz preserves the existing database if migration validation fails.

1. In the old version, open **Settings → Export and Restore** and download both
   files without editing the data between downloads. Earlier builds show the
   downloads under **Settings → Your data**. Keep the database backup and image
   used to create the exports.
2. Start the new image with a separate empty data volume. Create a login for each
   account you are moving. Keep the old volume available for rollback.
3. Before adding entries or creating setup, restore **Settings JSON** in each
   new account. Then use **Restore Entry CSV** to review and restore its ledger.
   The [portability contract](specs/data-portability.md) documents the file limits
   and what the transfer preserves. Credentials and original import history are
   outside the two-file transfer.
4. Before switching over, compare entry counts and totals with the old version.
   Check representative categories, sources and budget receipt links if present.
   Keep the old database and matching image available for rollback.

