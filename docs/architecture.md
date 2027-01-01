# Architecture and repository structure

This document owns runtime structure and technical decisions. See the
[specification index](specs/README.md) for feature status and behavior, and the
[development guide](development.md#verification-status) for current verification limits.

## Runtime

One Rust/Axum process serves `/api` and the built SvelteKit 3 static interface.
SQLite uses SQLx, versioned migrations, foreign keys, WAL, and a busy timeout.
There is one Rust crate and one frontend package. Docker uses separate build
stages; only the binary, static assets, and runtime system dependencies ship.

The application tracks `Cargo.lock`; Rust checks and production builds use
`--locked` to keep native and container builds on the reviewed dependency resolution.

During development, Vite serves the UI and proxies `/api` to Rust. Deployment uses
one origin. Rust owns authorization, validation, persistence, and financial
calculations. The browser owns interaction and exact presentation of cents
strings. Credentials/CSRF handling stay at the HTTP boundary.

Each user starts with EUR, an unlocked currency and session version zero.
Insert triggers permanently lock the currency on the first entry, budget month
or import batch, including through restore. Password reset advances the session
version so existing sessions fail their next authentication check.
Currency changes and financial writes check the displayed currency inside
`BEGIN IMMEDIATE` so competing first saves cannot change the unit of an amount.
File snapshots read currency and data together. Account reset retires the owner
ID and starts again with unlocked EUR. Browser-local [formats](specs/manual-ledger.md#regional-preferences-and-currency)
affect presentation only. The API keeps calendar dates and integer-cent strings.

Rust is an intentional learning choice, not a response to high throughput needs.
SQLite avoids a separate service for personal use. Responsive web covers laptop
and phone use; native packaging and offline synchronization are deferred.

## Current layout

```text
AGENTS.md                 Overall conventions and working agreement
backend/
  AGENTS.md               Rust-specific conventions
  src/
    main.rs               CLI, configuration, server lifecycle
    lib.rs                Application/router assembly
    auth.rs               Identity, sessions, CSRF
    ledger.rs             Optional sources, entry writes and legacy monthly reads
    refunds.rs            Ownership, link limits and deletion protection
    reports.rs            Paginated entry queries and dashboard read snapshots
    reports/category_spending.rs  Exact monthly spending buckets and shares
    reports/trends.rs      Owned annual and rolling income/expense/category series
    reports/split.rs       Selected-month expense distributions and balanced averages
    budgets/              Monthly plans, validated income receipts and exact reports
    classification.rs     Owned categories/labels, setup and atomic assignments
    onboarding.rs         Account setup progress and step transitions
    classification_deletion.rs  Counted deletion with stale-review protection
    rules/                Deterministic matching, owned rules and history application
    imports/              CSV parsing, preview, matching, commit and batch history
    backup/               Account recovery, validated replacement and ID remapping
    settings_portability/ Versioned setup snapshots and empty-account restoration
    domain.rs             Pure parsing/calculation rules
    db.rs                 SQLite setup and migrations
    error.rs              Shared safe API errors
  migrations/             Versioned SQL
  tests/ledger.rs         Shared SQLite/API harness for tests/ledger/ feature modules
frontend/
  AGENTS.md               Svelte/TypeScript conventions
  src/routes/             Application destinations, including Settings
  src/lib/App.svelte      Session shell, navigation, shared entry/import actions
  src/lib/features/       Dashboard, Entries, import review and batch removal
  src/lib/components/     Reused visual/interaction primitives
  src/lib/api.ts          HTTP types/client and session token boundary
  src/lib/money.ts        Exact amount/date display helpers
  tests/                  Focused frontend logic tests
  e2e/                    Browser journeys and isolated test server
scripts/                  Small development helpers
.githooks/                Explicitly installed Git hooks
docs/
  development.md          Local setup, checks, resets and verification evidence
  deployment.md           Container images and private runtime operations
  product.md              Goals, scope, sequencing, open product choices
  architecture.md         Runtime, boundaries, structure and major tradeoffs
  specs/                  Detailed behavior and acceptance examples by feature
  agent-testing.md        Sandbox-specific test guidance
  feature-workflow.md     Small feature chats, reviews and temporary handovers
Dockerfile / compose.yaml Deployment definition
Makefile                  Named, repeatable development/check commands
```

## How this grows

Use a light hybrid: feature modules for application behavior and a small shared
infrastructure boundary. Do not organize the whole app into global controllers,
services, repositories, and DTO directories, which scatter each feature.

Keep the present flat Rust modules while they remain understandable. As a feature
grows, a module such as `ledger.rs` can become `ledger/` with only the submodules
it needs: HTTP handlers, operations, queries, or types. Imports should have their
own source adapters and normalization logic rather than being added to ledger
handlers. Pure financial rules remain independently testable. Cross-feature
operations should call explicit operations, not another feature's HTTP handler.

On the frontend, routes compose feature components. Extract source/transaction
forms and ledger panels when changing those independently. Once justified, keep
related UI under `src/lib/features/ledger/` or `features/imports/`; shared UI
primitives belong under `src/lib/components/` only when reused. Avoid empty
scaffolding directories, generic utility collections, and required layers.

## Guardrails

- Ownership comes from the server session and is enforced in database operations,
  including related source/entry IDs.
- Exact financial rules, dates, source provenance, and incomplete-history semantics
  follow the feature/product specs. Schema constraints and tests reinforce them.
- Ledger mutations are atomic and serialized with `BEGIN IMMEDIATE`. Transactions
  own a user independently of the optional source. The source join is a left join
  so manual entries remain in reports. Composite foreign keys enforce source
  ownership when a source is supplied.
- Manual creation derives a UUID from the authenticated owner and a random
  submission key using SHA-256. The transaction primary key serializes retries
  without an extra table. Compare live fields and assignments under the write
  lock. This bounds retry protection to the [entry lifetime](specs/manual-ledger.md).
- Imports reparse a bounded CSV for preview/commit, keeping preview stateless.
  Commit revalidates under `BEGIN IMMEDIATE` so repeated/concurrent submits are
  idempotent. Original file/record and source-scoped bank evidence live separately
  from mutable transactions; raw uploads are not persisted.
  Deletion clears linked evidence and permits reimport.
  Owned reusable layouts and revisions pin profile interpretation
  at preview/commit. Commit checks the revision under the write lock and stores an
  immutable layout snapshot on the batch and original row evidence. Description
  and classification drafts affect new transactions only; original parsed fields continue to drive
  matching. Same-file reinterpretations that change original fields conflict.
  Batch counts/member roles and transaction revisions support
  removal with a review fingerprint rechecked under the write lock. Existing
  `added` versus `known`/`matched` roles express one creating batch without an
  additional ownership table. See [import history](specs/import-history.md) for
  removal rules and the [CSV spec](specs/csv-import.md) for matching semantics.
- Classification vocabulary uses a kind discriminator for category versus label.
  Separate category/label assignment tables enforce one category per entry and
  multiple labels without rebuilding the financial ledger. Composite foreign keys
  enforce ownership and vocabulary kind. No category assignment means Uncategorized.
  Imports validate selected drafts under the same write lock and capture the
  initial revision after assigning category/labels, keeping initial classification
  inside the import baseline. Assignment triggers increment the existing revision
  for subsequent import-removal protection;
  renaming/archive does not rewrite ledger entries. The label palette migration
  broadens the classification colour constraint in place, preserving IDs and
  references. Filters use EXISTS rather than
  multiplicative joins, and entry classification is loaded inside report snapshots.
- Local rules use owned normalized targets and a per-user ruleset revision
  in the schema. Pure matching is separate from HTTP/storage. Import preview
  carries that revision; commit rechecks it under the existing write lock before
  assigning suggestions. Explicit classification drafts override suggestions;
  conflicting categories require an explicit choice. The import review groups
  selected rows locally. Commit checks the resulting pattern against the final
  additions and ruleset in the write transaction before returning any rule draft.
  Receipt drafts are transient. Source restrictions are optional and independent
  of parsing profiles. Manual entry requests suggestions without changing normal
  entry-creation semantics. History application and
  classification deletion use fingerprints rechecked atomically. Archiving/deleting
  a target pauses dependent rules and invalidates stale rule previews. No external
  services, model runtime, or custom rule scripting language is needed.
- Single-field and grouped PATCH operations preserve unrelated entry edits. The
  editor saves changed fields and classification assignments under one write lock.
  Entry origin is
  stored independently of editable source metadata. The clean schema contains
  optional sources and no retired account/balance tables; see the
  [ledger spec](specs/manual-ledger.md#schema-baseline).
- The session shell coordinates shared entry/import actions and refreshes active
  feature reads after mutations. The root SvelteKit layout retains the shell and
  its session, sources, and classification catalog across client-side navigation.
  Route loads identify the feature view, which fetches its own data. Feature
  components ignore superseded responses.
  Reporting uses checked integer totals in Rust and one read transaction per
  response, avoiding SQLite integer SUM overflow. It loads matching amounts,
  not all entry metadata; streaming aggregation can follow if volume warrants it.
  The monthly category breakdown joins only the single category assignment,
  accumulates checked spending and rounded shares in Rust, and shares the dashboard
  snapshot. It never joins labels, so overlapping labels cannot multiply amounts.
- Appearance initializes before paint through CSS theme tokens. Local view
  preferences contain no financial or authentication data; see
  [appearance behavior](specs/manual-ledger.md#appearance-and-user-menu).
  Entries and selectable import rows share components and Svelte actions under
  `src/lib/components/selection/`. Separate fade and rotating-background layers
  preserve 3D faces, cancel interrupted effects, and clean up listeners. No
  animation package or backend selection state is needed. The dashboard's
  month-only picker uses native buttons and a year input, avoiding a day-calendar
  dependency; [reporting](specs/reporting.md) defines navigation and focus behavior.
- Password hashing uses Argon2id; `tower-sessions` and its SQLx SQLite store manage
  opaque sessions. No custom crypto or session-token implementation.
- **v0.2.0 is the definitive baseline.** The final pre-deployment squash
  replaces six development migrations with `0001_initial.sql`. It creates
  the final schema directly. The old SQLx history is incompatible even where
  the application schema is equivalent. Keep this baseline and every released
  migration immutable. Append numbered migrations starting at `0002`. SQLx
  hashes exact bytes, so `.gitattributes` pins LF and `backend/build.rs` tracks
  migration directory changes for the embedded migrator.
- Server and CLI startup check the baseline and run SQLx in one immediate
  transaction before enabling WAL on the pool. This prevents a journal-mode
  change or committed migration metadata on rejection. See the
  [transition procedure](deployment.md#upgrades-that-require-a-clean-database).
  App assembly cleans expired sessions and session loading enforces expiry.
- Tests use synthetic data and temporary databases. Full checks run through
  `make check`, including in GitHub Actions for pull requests to `dev`/`main` and
  pushes to either branch. Successful `dev` and `main` pushes build and smoke-test
  native amd64/arm64 container images before publishing their combined manifest
  to GHCR. CI delivers images; the owner explicitly deploys a selected digest to
  the isolated private runtime. [Development](development.md) owns setup/checks;
  [deployment](deployment.md) owns image delivery and runtime operations.

## Decision records

Give each material decision a searchable heading here. Explain the constraint,
choice and consequences, and link to the relevant spec or test. When a decision
changes, identify what it supersedes. Reserve `docs/decisions/` for longer
tradeoffs such as changing storage or adding synchronization. Keep routine
implementation details in the code and observable behavior in feature specs.

### Report transfers and refunds consistently

The ledger_activity view resolves refund categories through the original
purchase without rewriting either entry. The reportable_transactions view
excludes marked transfers. [Reports](specs/reporting.md) use the spending flag with signed cents
to distinguish a refund from income, even when monthly spending is negative.

### Keep plans separate from recorded entries

[Budget storage](specs/planning.md#api-and-evidence) uses owned month revisions, optional category target rows and named
expected income with unique per-owner receipt links. Saves validate
the complete draft under the SQLite write lock. Receipt totals are read from the
current ledger, with explicit calendar cutoffs; plans never create ledger entries.
Category deletion includes affected budgets in its review fingerprint and advances
plan revisions. Average report rounding is performed on the backend so category
slices reconcile to the displayed average total.

### Preserve evidence for imports without a source

[Import sources](specs/csv-import.md#imports-without-a-source) are nullable, with evidence/history ownership enforced by foreign
keys. Import evidence uses an explicit non-null scope key for uniqueness
when source is null. Unspecified imports only auto-recognize exact file/row
repeats; cross-file matches stay suggestions. Explicit sources retain stable-ID
matching. No implicit source rows are created. Receipt link changes advance
transaction edit revisions only when the association actually changes.

### Reuse import review for portable entries

[Portable entry CSV](specs/data-portability.md#csv-contract) uses the existing import parser/review/commit flow with an
explicit native header. The schema stores per-owner entry/source reference
aliases separately from bank evidence, allowing fresh-install IDs without losing
portable identity. Export reads all owned entries and classification in one
snapshot. Native restoration resolves/creates names and sources under the import
write lock, preserves origin and saved assignments, and protects current edits by
comparing reference matches to live fields. Normal bank import limits and routes
remain unchanged; bounded native restore endpoints accept larger snapshots.

### Track setup progress separately

[Account setup progress](specs/onboarding.md#api-and-verification) is stored per user independently of Settings JSON. The
settings restore and starter setup operations record the corresponding progress
transition under the same SQLite write lock as their data changes. Existing
accounts acquire progress lazily without modifying their entries or setup.

### Validate full account replacement

[Account backup](specs/data-portability.md#account-backup) uses an explicit
allowlist, a single read snapshot and a trial restore into migrated in-memory
SQLite. A fingerprint binds the preview to the user, file and current data.
Commit rechecks under BEGIN IMMEDIATE and reruns the same replacement and
validation. Assignment triggers run before restoring edit revisions so batch
protection survives. Extend the manifest and round-trip tests with persisted
features. Keep shipped file versions readable when the schema changes.

### Recheck local account changes before committing

[Local account administration](deployment.md#local-account-administration)
shares the backup manifest and its child-first cleanup. The CLI releases the
read transaction before prompting and checks the owner, session version and
data fingerprint under a write lock. Reset changes the internal owner ID after
cleanup so a request authorized before reset cannot repopulate the new ledger.
Deletion removes the owner in the same transaction.

### Restore settings into an empty account

[Settings portability](specs/data-portability.md#settings-json) uses typed version-1 JSON and an empty-account restore guard,
rechecked under `BEGIN IMMEDIATE`, avoiding speculative merge/overwrite semantics.
All local relationship IDs are remapped to new owned IDs. The schema stages
expected-income portable receipt references until CSV restoration reconnects them
inside its existing transaction. Outstanding receipts survive re-export and block
budget edits; reports expose their count rather than presenting a complete restore.

### Count shared purchases once in label reports

A purchase can carry several labels. Use the existing [Ledger filter](specs/reporting.md#entries)
and its all-page spending total for a monthly label view. A union counts each
transaction once. Separate label totals cannot form slices of a spending chart.

### Confirm transfer suggestions separately

Description rules can match purchases as well as movements between owned accounts.
Excluding a transaction changes gross figures even when opposite legs cancel.
[Transfer rules](specs/labeling-rules.md#applying-to-existing-history) therefore need
an explicit choice during import or a separate historical confirmation. Both bulk
paths use the same eligibility checks and recompute impact under the write lock.
