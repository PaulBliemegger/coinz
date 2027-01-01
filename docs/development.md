# Development

This guide owns local setup, checks and disposable database resets. See
[deployment](deployment.md) for container images/runtime configuration and
[privacy](privacy.md) for the synthetic-data boundary.

## Prerequisites and startup

Requirements: Bash, Make, a C compiler/build tools for SQLite, rustup, Node
**24.22.3**, and pnpm **11.25.0**. The Rust version is pinned in
[rust-toolchain.toml](../rust-toolchain.toml); rustup installs/selects it when Cargo
runs in this checkout. `.node-version` records the tested Node version.

Install rustup using the [official Rust instructions](https://www.rust-lang.org/tools/install)
and Node using your usual version manager or [Node downloads](https://nodejs.org/en/download).
With Node installed, install the pinned package manager:

```sh
npm install --global pnpm@11.25.0
make setup
cargo run --locked -- create-user alex
make dev
```

Open [http://localhost:5173](http://localhost:5173). Use this exact host: `127.0.0.1:5173`
is a different origin and `make dev` rejects its writes. An origin mismatch names
the configured app address; a CSRF/session mismatch asks you to refresh.
The frontend proxies `/api` to Rust on `127.0.0.1:3000`; `make dev` configures the matching frontend origin.
Ctrl-C stops the development launcher. You can instead run `make backend` and
`make frontend` in separate terminals.

The initial Rust build downloads and compiles dependencies and can take several
minutes. Later builds reuse `target/`. No external database server is needed.

To opt into the included pre-commit hook:

```sh
make hooks
```

It runs `make quickcheck` on the working tree. Hook installation is optional and
changes your local Git configuration.

`Cargo.lock` is tracked for this application. Rust checks and production builds use
`--locked` so they use the reviewed dependency resolution. Include lockfile changes
when intentionally updating Rust dependencies.

## Local demo accounts

After `make setup`, run `make demo` instead of creating a user. This builds the
frontend and serves it with the Rust example at
[http://127.0.0.1:4173](http://127.0.0.1:4173). The first launch seeds an
isolated SQLite database. Later launches keep your changes. Restart the command
to rebuild after code changes. Use `make dev` for hot reload.

Use **`coinz-demo-only`** for all five logins. These public credentials are
only for the loopback demo. Use synthetic data and a separate browser profile.
Sign out to switch accounts or use separate browser profiles side by side.

| Login | Starting point | Try this |
| --- | --- | --- |
| `blank` | First login, no setup | Walk through onboarding or restore settings |
| `ready` | Empty Ledger, five categories, four labels, one source and two CSV profiles | Import `quick.csv` and categorise seven entries |
| `rules` | Same as `ready` with five enabled rules | Import the same file and compare the three suggested assignments |
| `inbox` | 106 uncategorised entries from `demo.csv` | Skip across pages, try Undo or preview `demo-overlap.csv` |
| `history` | 500 entries, 22 monthly plans, labels and rules | Open Trends for 2026 or Budget for November 2026 |

See [import examples](../examples/imports/README.md) for the files and expected
results. Dates are fixed so you can compare runs. Pick the fixture month if the
current month is empty.

### Reset the demo

Stop the demo with Ctrl-C. To replace **all five demo accounts**, including
their sessions, imported entries and edits, run from the project root:

```sh
make demo-reset
make demo
```

Reset exits after restoring the fixtures. It refuses to run while the demo
holds its lock. Both commands use only the marked `.coinz-demo/` directory in
this checkout and ignore `COINZ_DATA_DIR`, bind and origin overrides. They
leave the regular `data/` directory alone. The regular server and container
do not create these logins. No schema migration or additional dependencies
are required.

## Tests and checks

```sh
make format          # Apply Rust and frontend formatting
make quickcheck      # Release version, formatting and frontend lint
make browser-install # One-time Chromium download for Playwright
make check           # Lint, tests, type checks, builds, desktop/phone journeys
```

Browser installation may report missing Linux system libraries; install the
packages requested by Playwright for your distribution. If you already have a
compatible Chromium browser, select its executable explicitly:

```sh
PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH=/absolute/path/to/chromium make check
```

Individual checks:

```sh
node --test scripts/release.test.mjs
cargo test --workspace --locked
cargo test --locked --example demo  # Check fixture counts, isolation and reset
cargo clippy --workspace --all-targets --locked -- -D warnings
pnpm --dir frontend check
pnpm --dir frontend test
```

Run browser tests locally from your terminal before pushing. These targets build
the same production artifacts as CI and start the existing isolated test server:

```sh
make browser-test
make browser-test PLAYWRIGHT_ARGS='--project=phone --grep="CSV subset"'
make browser-debug PLAYWRIGHT_ARGS='--project=phone --grep="CSV subset"'
```

`browser-debug` opens the browser and Playwright Inspector so you can step through
the failing action and inspect its locator. Start with a single failing journey,
fix and rerun it locally, then run `make check` before pushing. CI verifies the
result. No Git commit or GitHub run is needed for each debugging attempt.
See [Playwright's debugging options](https://playwright.dev/docs/test-cli#common-options).

Each invocation creates a fresh synthetic database in the OS temporary directory.
Playwright asks the test server to shut down gracefully so it can remove its run
directory. Prefer restarting the command between debugging attempts: the current
journeys share their project user's state within a server lifetime, so repeated
execution in a long-running UI/watch session can collide with earlier fixture
names. App changes require rebuilding the artifacts; the Make targets do that.
For test-only changes, rerun `pnpm --dir frontend exec playwright test` with the
same project/title arguments to reuse the existing builds.

Keep the full suite at one worker: several files share and clean up the same
project user's entries. Raising the global worker count requires isolated test
data first. The settings portability desktop/phone journeys use separate accounts
and can run together with
`make browser-test PLAYWRIGHT_ARGS='e2e/settings-portability.spec.ts --workers=2'`.

Playwright uses `127.0.0.1:4100`, synthetic credentials, and a temporary database.
It does not use your development or Compose database. Close anything already
using port 4100. Failure traces/screenshots go under `frontend/test-results/`.

A restricted agent sandbox must permit local sockets/listening and browser
processes for these tests. A startup timeout alone does not prove an app bug.
See [agent testing](agent-testing.md). Tests run in your own terminal
are independent of the agent's sandbox policy.

## Development schema baseline and reset

The [v0.2.0 baseline](architecture.md#guardrails) replaces every earlier
development history, including the six-migration build. Never edit released SQL
or migration metadata. Migration `0002_transfer_rules.sql` upgrades v0.2.0 in place.
Existing rules default to no transfer action. Back up before upgrading. For rollback
restore the pre-upgrade backup alongside the previous binary as described in
[updates and recovery](deployment.md#updates-and-recovery). Never remove SQLx history.
For retained data from incompatible pre-baseline versions follow the [separate-volume transition](deployment.md#upgrades-that-require-a-clean-database).

For disposable local development data using the default `data` directory,
stop `make dev` with Ctrl-C, then run from the repository root:

```sh
rm -f -- data/coinz.sqlite3 data/coinz.sqlite3-wal data/coinz.sqlite3-shm
cargo run --locked -- create-user alex
make dev
```

This deliberately removes all local users, sessions and financial/setup data;
choose your username when recreating the account. If you set `COINZ_DATA_DIR`,
use that directory instead of `data`. No export or restoration is needed for
disposable fixtures; import the synthetic demo again if desired.

Keep SQL files at LF. If a database created with the definitive baseline fails
checksum validation, verify the binary and migration bytes before proceeding.

### Baseline verification

Run `cargo test --locked --test schema` and
`cargo test --locked --test ledger restores_281dd86`. The latter uses the
[synthetic export pair](../backend/tests/fixtures/281dd86) captured from
`settings_restore_round_trip_relationships_receipts_and_user_isolation` at
`281dd86` after adding the composed-description profile. To reproduce it, save the
final Settings response (pretty-printed JSON) and Entry CSV before the
destination restore. Generated local IDs can differ.

For the squash we applied the six SQL files from `0b8474d` in order and the
new baseline separately to temporary SQLite databases with foreign keys on.
Application schema names, owners and SQL (ignoring formatting whitespace)
matched for 23 tables, 45 indexes including automatic indexes, 13 triggers
and two views. We compared `table_xinfo`, `foreign_key_list`, `index_list` and
`index_xinfo`, and both databases passed foreign key and integrity checks.
SQLx history intentionally differs. The CLI rejected populated synthetic
six-version histories in WAL and DELETE mode with unchanged database bytes.

## Verification status

### 2027-01-01, v0.2.2 workflow refinements

Local `make check` passed on application revision `dd75529`, including 103
Rust tests, 26 frontend tests, both production builds and 120 Chromium journeys
across desktop and phone. The 20-entry keyboard Focus journey passed in both
projects. The initial full run showed that the regional-preferences journey
still expected the old Settings reload behavior. The updated journey verifies
the saved preferences on `/settings` before returning to Overview.

[Running-app screenshots](designs/workflows/README.md#running-app-references)
use synthetic data in light and dark appearances, with phone and scale emulation.
Owner acceptance is pending.

### 2026-12-25, v0.2.1 implementation branch

`make quickcheck` and a fresh `make check` passed, including release checks,
Clippy, 95 Rust tests, Svelte diagnostics (zero errors or warnings), 24 frontend
tests, both production builds and 96 Playwright cases across desktop and phone.
The first browser run exposed five failures in checks using the previous
Ledger and CSV layouts. Updated those journeys to exercise the new controls.
Independent review also found stale choices after duplicate decisions. Regression
cases cover switching to a match and returning to a previously edited addition.

Used Node 24.24, pnpm 11.25, Rust 1.100 and headless Chromium 158 via
`PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH` with synthetic fixtures. Checked layouts
from 320 to 1440 CSS pixels. At 390 × 844 the Ledger went from zero complete
entries to three before scrolling. Physical phone keyboards, browser zoom and
a live host upgrade still need device or operator verification.

### Earlier v0.2.0 stabilization

2026-12-19, v0.2.0 stabilization with Node 24.22.3 and pnpm 11.25.0.
`make quickcheck` passed. The first `make check` failed the currency versus
first-budget concurrency assertion. It passed alone and with
`RUST_TEST_THREADS=3 make check`. The latter passed release tests, Clippy,
90 Rust tests, Svelte diagnostics (no errors or warnings), all 12 frontend
test files and both production builds. Playwright server startup failed in
the default sandbox, which denied loopback. The original concurrency failure
has no confirmed cause.

Browser checks used those builds in a separate sandbox with private loopback,
no external network, fresh profiles and temporary synthetic SQLite databases.
The combined run stopped with exit 137 after 72 journeys. Of 46 desktop
journeys, 45 passed on that run. The duplicate-choice test needed to expand
the second row before selecting it. The corrected test passed separately on
desktop and phone, followed by clean formatting, lint and Svelte checks.
A fresh run of the entire phone project passed all 46 journeys. All 92 cases
therefore passed across runs. Reviewed the interrupted-save warning at 1440
and 375 CSS pixels and the desktop export controls.

### Earlier verification before stabilization

`make quickcheck` passed. The default sandbox denied loopback and Chromium
startup. The isolated rerun used a disposable copy of the source, private
loopback, no external network, fresh browser profiles and synthetic SQLite data.
`make check` passed in that environment, including three release tests, Clippy,
84 Rust tests, Svelte diagnostics (zero errors or warnings), 24 frontend tests,
both production builds and all 84 Chromium journeys (42 desktop and 42 phone,
one worker, no skips).

The checkout contained 82 Playwright cases before verification. A CSV review
locator still expected an ISO display date, and exact label lookups missed the
regional selects. The updated tests check the displayed date and exact combobox
names. A new [large CHF and transfer case](../frontend/e2e/onboarding.spec.ts)
runs in both projects. The review found split signs and digits in large totals,
a clipped Ledger search hint and incorrect singular counts in import review.
The fixes preserve the exact amounts and use count-specific accessible names.

Reviewed rendered Chromium screenshots at 320, 375, 1024 and 1440 CSS pixels.
Ten additional disposable Playwright checks passed across phone and laptop
layouts. They exercised all four currencies with both number formats, all four
date orders, leap-day calendar selection, invalid dates, keyboard editing,
touch emulation, legacy EUR CSV rejection in USD and all five palettes in
light and dark. See the [release handoff](handoffs/v0.2.0.md#outstanding-signoff)
for remaining manual checks.

Three offline release tests cover version increases, interrupted publication,
conflicts and stale runs. Workflow YAML, embedded shell syntax, smoke script
syntax and simulated publication order were checked locally. Neither native
container smoke job nor GitHub/GHCR publication was executed here.

These results cover the source and synthetic test environment. Verify each
installation separately using the [upgrade checklist](deployment.md#upgrade-checklist).
Update this snapshot at meaningful verification boundaries. Keep detailed run
history in CI or the associated change review.
