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
cargo run --locked -- create-user wabo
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

## Planned maintenance

The temporary [code cleanup plan](code-cleanup-plan.md) describes the proposed
behavior-preserving slices from the repository review. It is separate from
[Pi deployment preparation](deployment.md#first-pi-trial); remove the plan and this
link when the work is complete or superseded.

## Tests and checks

```sh
make format          # Apply Rust and frontend formatting
make quickcheck      # Formatting checks and frontend lint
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
cargo test --workspace --locked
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

`backend/migrations/0001_initial.sql` is the clean pre-v0.1 schema baseline.
The earlier 14-migration development history is no longer supported. New databases
start directly with the active schema; retired opening-balance/snapshot tables
are omitted. Future schema changes use new numbered migrations.

An existing database from the earlier history will fail migration validation.
Startup never deletes data or rewrites migration checksums. For disposable local
development data using the default `data` directory, stop `make dev` with Ctrl-C,
then run from the repository root:

```sh
rm -f -- data/coinz.sqlite3 data/coinz.sqlite3-wal data/coinz.sqlite3-shm
cargo run --locked -- create-user wabo
make dev
```

This deliberately removes all local users, sessions and financial/setup data;
choose your username when recreating the account. If you set `COINZ_DATA_DIR`,
use that directory instead of `data`. No export or restoration is needed for
disposable fixtures; import the synthetic demo again if desired.

When keeping data across a future deliberate development reset, use the
[settings JSON and entry CSV workflow](specs/data-portability.md).
A checksum error on a database already using this baseline can also indicate
modified migration bytes: keep SQL files at LF and rebuild before diagnosing it.
Do not bypass checksum validation or delete migration metadata.

## Verification status

2026-12-17, account setup, history rule suggestions, and CSV duplicate reasons.
Formatting, lint, 68 Rust tests, frontend type and unit checks, and both
production builds passed. The managed sandbox blocked Playwright server startup
during `make check`. A separate, network-isolated Playwright run with a temporary
synthetic database passed 66 of 72 desktop and phone journeys. After correcting
the onboarding test selectors, all eight onboarding journeys passed in a focused
rerun, including the six that initially failed. Visual review covered onboarding,
rule suggestions, and same-file duplicate review on desktop and phone. Frontend
checks used Node 26 and emitted the engine warning.

2026-12-16, Transactions heading and Budget surfaces. Formatting, lint, Rust
and frontend checks and tests, and both production builds passed. The sandbox
blocked the Playwright server during `make check`. The separate synthetic
localhost suite passed 58 journeys. The desktop and phone Budget journeys
passed on retry with a longer timeout. The browser checks and visual review
covered heading placement and dark-mode Budget surfaces at both widths.

2026-12-13, Transactions refinements. Formatting, lint, Rust and frontend
checks and tests, and both production builds passed. The full synthetic
Playwright run passed 59 journeys and found a Ledger pill hit-area issue.
After the fix, the affected desktop and phone journeys were rerun. Visual
review covered the stable Transactions toolbar, the Imports and Organise
cards, 320-pixel layout, and the 16- and 32-pixel favicon.

2026-12-13, visual refresh for issue 29. Formatting, lint, Rust and frontend
checks and tests, and both production builds passed. The sandbox blocked the
Playwright server during `make check`. A separate synthetic localhost run
passed all 60 desktop and phone journeys. Focused retests covered the compact
bulk bar, selection animation, and phone header. Synthetic visual review
covered desktop and phone in light and dark, plus overflow and reduced-motion
checks at 320 pixels. Frontend checks used Node 26 and emitted the engine warning.

2026-12-13, Overview and Trends loading stability. Formatting, lint, Rust and
frontend checks and tests, and both production builds passed. The sandbox blocked
the Playwright server during `make check`. All 60 browser journeys passed in
separate desktop and phone localhost runs with temporary synthetic data. Delayed
requests verified the reserved category panel and annual total, continued annual
chart visibility during a category change, and split picker focus and position
across a year change. Loading views were visually reviewed at both widths.
Frontend checks used Node 26 and emitted the engine warning.

2026-12-12, Overview activity loading. Formatting, lint, Rust and frontend
checks and tests, and both production builds passed. The sandbox blocked the
Playwright server during `make check`. All 60 browser journeys passed across
two localhost runs with temporary synthetic data. The first run ended after
49 passing journeys, and the remaining 11 passed on a fresh synthetic server
on an alternate port. The delayed Overview test verifies the activity card’s
position and height and confirms that reduced motion disables the fade. Loading
and populated states were visually reviewed at desktop and phone widths.
Frontend checks used Node 26 and emitted the engine warning.

2026-12-12, persistent navigation shell. Formatting, lint, Rust and frontend
checks and tests, and both production builds passed. The sandbox blocked the
Playwright server during `make check`. With a temporary synthetic database on
localhost, 54 of 58 journeys passed in the full browser run. The four affected
journeys passed on rerun after fixing the paused request in the navigation test
and opening a fresh page after seeding the entry filter fixture. The navigation
test covers loading with the same header and navigation, Back and Forward, and
no repeat session, sources, or classification requests. The loading view was
visually reviewed at desktop and phone widths. Frontend checks used Node 26
and emitted the engine warning.

2026-12-12, Trends month and category controls. Formatting, lint, Rust and
frontend tests, frontend type checks, and both production builds passed.
The sandbox blocked Playwright server startup during `make check`. A separate
localhost run passed all 56 desktop and phone journeys with temporary synthetic
data. Trends was visually reviewed at both widths. The browser journey verifies
native keyboard category selection and choosing a split month in another year
while retaining the annual charts' year. Frontend checks used Node 26 and emitted
the engine warning.

2026-12-12, Budget hierarchy and Trends monthly comparisons. Formatting, lint,
Rust tests, all 11 frontend unit-test files, frontend type checks, and both
production builds passed. The sandbox blocked Playwright server startup during
`make check`. Separate localhost runs verified all 56 desktop and phone journeys
with temporary synthetic data. The full run passed 55 journeys and exposed a
reload-timing issue in the Budget test helper. After making that helper wait for
the Edit controls, both desktop and phone Budget journeys passed on rerun.
Expected-income and allocation editing, visible allocation/spending figures,
year/month controls, expandable comparisons, missing plans, zero targets,
retry and edit navigation were checked. Budget and Trends were visually reviewed
on desktop and phone, including the expanded comparison's phone layout.
Frontend checks used Node 26 and emitted the engine warning.

2026-12-12, Budget editing in place and resumable monthly drafts. Formatting,
lint, Rust tests, all 11 frontend unit-test files, frontend type checks, and both
production builds passed. The sandbox blocked Playwright server startup during
`make check`; a separate localhost run passed all 56 desktop and phone journeys
with temporary synthetic data. Budget journeys cover leaving for Overview or
Entries and returning to save or cancel the same draft, plus month changes,
copying with the month picker, and invalid receipt correction. Saved, editing,
and resumed-draft views were visually reviewed at desktop and phone widths,
including dark mode. Frontend checks used Node 26 and emitted the engine warning.

2026-12-12, Monthly plan editing and budget comparisons. Formatting, lint,
Rust and frontend tests, frontend type checks, and both production builds
passed. The sandbox blocked Playwright server startup during `make check`.
A separate localhost run passed all 56 desktop and phone journeys with a
temporary synthetic database. The monthly editor, receipt linking, discard
dialog, category comparisons and Trends table were visually reviewed at both
widths. Frontend checks used Node 26 and emitted the engine warning.

2026-12-12, Settings export and restore. Formatting, lint, Rust and frontend
tests, frontend type checks and both production builds passed. The sandbox
blocked Playwright startup during `make check`; a separate localhost run
passed all 56 browser journeys with temporary synthetic data. Export, settings
preview and entry review were visually checked at desktop and phone widths.
Frontend checks used Node 26 and emitted the engine warning.

2026-12-10, Overview and Trends. Formatting, lint, Rust and frontend tests,
frontend type checks and both production builds passed. The sandbox blocked
Playwright server startup during `make check`. All 56 desktop and phone
journeys passed across separate localhost runs with temporary synthetic data.
Overview and Trends, including the category doughnuts, were visually reviewed
at both widths. The synthetic settings fixture restored its two monthly plans.
Frontend checks used Node 26 and emitted the engine warning.

2026-12-10, color palettes and first-launch picker. Formatting, lint, Rust and
frontend tests, frontend type checks, and both production builds passed. The
sandbox blocked Playwright server startup during `make check`. A separate
localhost run passed all 56 desktop and phone journeys with temporary synthetic
databases. The Ledger, picker, and Settings were visually reviewed at both
widths, and contrast was checked across all five palettes in both modes.
Frontend checks used Node 26 and emitted the engine warning.

2026-12-10, import confirmation and batch removal. Formatting, lint, Rust and
frontend tests, frontend type checks, and both production builds passed. The
sandbox prevented Playwright from starting its server during `make check`. A
separate run with localhost access passed all 50 desktop and phone journeys
using temporary synthetic databases. The import confirmation was visually
reviewed at both widths. Frontend checks used Node 26 and emitted the engine warning.

2026-12-08, CSV review groups and rule drafts. Formatting, lint, Rust and
frontend tests, frontend type checks, and both production builds passed.
Playwright ran separately with localhost access and passed all 48 desktop and
phone journeys using temporary synthetic databases. The group review and
category picker were visually reviewed at both widths.

Snapshot, 2026-11-24: after the clean schema reset, the owner confirmed the local
app works and the tests passed. Earlier owner-run checks also covered CSV and
settings JSON restoration. The agent-run baseline checks passed formatting/lint,
Clippy, 57 Rust tests, frontend type checks, 9 frontend unit-test files and both
production builds. Agent-run Playwright reached server startup but the sandbox
denied sockets; the owner subsequently reported a passing run. Owner-run results
are reported evidence, separate from checks executed by the agent.

The shared synthetic UI was reviewed at desktop/phone widths during portability
work. Native and browser checks do not establish Pi runtime performance or prove
that the latest container image has been deployed. The first Pi trial remains to
be performed; see [deployment](deployment.md#first-pi-trial).

Use the pinned toolchain versions above. Some prior agent checks used Node 26 and
reported an engine warning; that does not change the supported Node version.
Future feature work should report its executed checks and limitations when handed
off. Update this snapshot at a meaningful verification boundary rather than
copying session status into every feature spec.
