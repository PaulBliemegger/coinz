# coinz

A personal finance notebook: clear spending insights, warm colors, and occasional
dry humor. Rust/Axum serves a static SvelteKit interface and stores data in SQLite.
One deployed container serves both the API and frontend.

coinz helps you understand recorded spending and make monthly plans from manual
entries or CSV imports. It is a self-hosted app for personal use, with local
accounts and no external bank connection.

The repository contains:

- `backend/`: Rust API, financial rules, SQLite schema and integration tests.
- `frontend/`: Svelte/TypeScript interface, unit tests and browser journeys.
- `docs/`: product scope, feature contracts and development/deployment guides.
- `examples/`: synthetic import files and a walkthrough.
- `scripts/`: development launcher, container smoke test and release checks.

## What works

- Local users, cookie sessions and isolated private data.
- Manual income/expenses, optional sources, inline editing and filtered entries.
- Categories, coloured labels and local description rules.
- CSV import profiles, guided mapping, duplicate review and protected batch removal.
- Monthly/yearly reporting, category spending and Trends charts.
- Monthly budgets, savings reservations and expected-income receipt matching.
- Per-user account backup and restore, Entry CSV and versioned Settings JSON.
- Light/dark appearance and responsive desktop/phone workflows.
- [One currency per account](docs/specs/manual-ledger.md#regional-preferences-and-currency), browser-local date and number formats, transfers and linked refunds.

Reports describe recorded entries, not live bank balances. Bank sync, recurring plans
and file-managed YAML profiles remain deferred. See [product scope](docs/product.md) and the
[feature specifications](docs/specs/README.md) for boundaries and behavior.

## Review a CSV import

1. Open **Ledger → Import CSV**. Choose a saved profile or map Date, Amount,
   and Description, then choose **Review entries**.
2. Check any possible duplicates and the category or label suggestions from
   existing rules.
3. If you see **Suggested groups**, open one to inspect the entries that share
   a phrase. Choose or create a category to assign it to the whole group.
4. Import the selected entries. On the receipt, open any rule draft you want to
   reuse, preview its matches, and save it for future suggestions.
5. Choose **Categorise this import** to finish outstanding entries. Use Focus
   for single choices or List to review similar entries and exclude exceptions.
   [Categorise](docs/specs/classification.md#categorise) in navigation covers all history.

To try a group, use two uncategorized rows on different dates with descriptions
like `MARKET NORTH 201` and `MARKET NORTH 202`. See the
[synthetic example files](examples/imports/README.md) for CSV layouts and the
[labeling rules spec](docs/specs/labeling-rules.md#import-review-and-consistency)
for the exact grouping and rule behavior.

### A monthly routine

1. Try the [synthetic examples](examples/imports/README.md) first. Import the month,
   review duplicates and missing descriptions, and accept transfer suggestions only
   for movements between your own accounts.
2. Open **View imported entries**. In **Ledger**, select any missed transfer legs and
   preview **Mark as internal transfer**. Use **Remove transfer status** to undo.
3. Check both income and spending in **Overview**. Open a category or label to see
   its entries. Compare **Budget** at the same cutoff, link salary once, and reserve
   savings separately. **Trends** shows the wider pattern.
4. Wrong file? Cancel before importing, or use **Ledger → Imports → Review**
   to inspect protected edits before removing additions. For full recovery use an
   [account backup](docs/specs/data-portability.md#account-backup). Follow the
   [backup and upgrade guide](docs/deployment.md#updates-and-recovery) before upgrading.

## Docker setup

Requirements: Docker Engine with the Compose and Buildx plugins. From the
repository root:

```sh
docker compose build
docker compose run --rm coinz create-user alex
docker compose up -d
```

Replace `alex` with your username. Enter a password when prompted, then open
[http://localhost:3000](http://localhost:3000) using that exact hostname. The
supplied Compose configuration builds from source and binds to loopback.
SQLite data persists in the `coinz-data` named volume mounted at `/data`.

Stop the app with `docker compose down`; the volume is retained. Update a local
source build with `docker compose up -d --build`.

See the [changelog](CHANGELOG.md) and [stable release procedure](docs/deployment.md#stable-release-procedure)
for pinned images, upgrades and recovery. Read [privacy](docs/privacy.md) before using real
data; the development agent must stay separate from the private runtime.

For forgotten passwords use [password reset](docs/deployment.md#local-password-reset).
[Account administration](docs/deployment.md#local-account-administration) covers
listing users, clearing a ledger and removing a login.

## Local development

Requirements: Bash, Make, C build tools for SQLite, rustup, Node **24.22.3** and
pnpm **11.25.0**. Rust is pinned by [rust-toolchain.toml](rust-toolchain.toml).

```sh
npm install --global pnpm@11.25.0
make setup
cargo run --locked -- create-user alex
make dev
```

Use a synthetic username and enter a test password when prompted. There are no
default credentials. Open [http://localhost:5173](http://localhost:5173) using that exact
hostname. Native development stores its database under `data/` by default.

For a ready-made local test database, run `make demo` after `make setup`.
The [demo accounts](docs/development.md#local-demo-accounts) range from a fresh
login to 500 entries. Stop the demo and use `make demo-reset` to restore them.

Try **Import CSV** with the checked-in [synthetic demo](examples/imports/README.md).
The walkthrough includes profile mappings, rules, expected totals and an overlap
file. Use synthetic data in the development checkout.

For prerequisites, browser debugging and disposable database resets, see
[development](docs/development.md). For container builds and published images,
see [deployment](docs/deployment.md).

## Checks

```sh
make quickcheck      # Release version, formatting and frontend lint
make browser-install # One-time Chromium download
make check           # Lint, tests, type checks, production builds and browser journeys
```

See [verification status](docs/development.md#verification-status) for check results
and limitations. Before upgrading an existing installation, follow the
[upgrade checklist](docs/deployment.md#upgrade-checklist).

## Keeping your data

Use **Settings → Account backup** for [complete account recovery](docs/specs/data-portability.md#account-backup).
The unencrypted file includes import history. Restoring replaces the signed-in
user’s saved financial data while keeping their login.

**Settings → Export and Restore** offers Entry CSV and Settings JSON downloads.
For a fresh installation, create a login, restore Settings JSON into the empty
account, then restore Entry CSV. The files exclude credentials and original
import history. See [data portability](docs/specs/data-portability.md) and
[database backups and upgrades](docs/deployment.md#updates-and-recovery).

Before entering real finances, read [privacy and development isolation](docs/privacy.md).
Keep the private runtime, financial data, logs and authenticated browser separate
from the development agent. Repository rules and ignore files do not enforce
that isolation on their own.

## Documentation

Each document owns one kind of information. Link to it rather than copying its
rules into another guide.

| Document | Purpose |
| --- | --- |
| [Development](docs/development.md) | Local setup, checks, browser debugging, schema resets and verification status |
| [Deployment](docs/deployment.md) | Container images, CI delivery, configuration and private runtime operations |
| [Product](docs/product.md) | Goals, boundaries and next steps |
| [Feature specs](docs/specs/README.md) | Observable behavior, API contracts and acceptance coverage |
| [Architecture](docs/architecture.md) | Structure and material technical decisions |
| [Design](docs/design.md) | Visual and interaction principles |
| [Privacy](docs/privacy.md) | Private runtime and development isolation |
| [Feature workflow](docs/feature-workflow.md) | Small implementation slices, reviews and temporary handovers |
| [Agent instructions](AGENTS.md) | Standing collaboration and coding rules, with scoped backend/frontend guidance |

[Makefile](Makefile) owns executable development/check targets. Detailed feature
behavior belongs in its spec; the README remains the entry point.
