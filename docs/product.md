# Product scope

## Purpose

Coinz is a private, self-hosted notebook for one person to understand recorded
income and spending and make realistic monthly plans in [one account currency](specs/manual-ledger.md#regional-preferences-and-currency). It should be quick
to use on a phone or laptop and reliable on modest hardware.
The bank remains authoritative for balances.

The everyday questions are “Where did my money go?” and “How does this month
compare with my plan?” Understanding longer-term patterns and exploring the
future cost of a decision are directions for later development.

## Current implementation

- **Overview** shows recorded monthly activity, spending by category and plan
  comparisons. Trends adds annual views and spending splits. Reports link
  back to the underlying [ledger entries](specs/reporting.md).
- **Ledger** combines manual entry and editing with search, Imports and Organise.
  **Categorise** offers Focus and reviewed List assignments. Users can defer [setup](specs/onboarding.md), record
  an expense without a source or category, and organise it later.
- **Budget** supports [monthly plans](specs/planning.md), category targets,
  savings reservations, expected income, receipt matching and copying a plan.

The [specification index](specs/README.md) tracks implemented behavior and
acceptance examples. The [design guide](design.md) covers appearance and interaction.

## Sources, not balance-bearing accounts

Preserve where imported entries came from: for example, a distinct bank export
stream. Sources help with filtering, duplicate matching, and eventual
transfer recognition. Two accounts at the same bank can have distinct sources.
Manual entries can omit a source; a source can be attached or removed later.

Do not require opening balances, complete historical account ledgers, snapshots,
or reconciliation to track spending. Neither creating a source nor recording an
entry should prompt for any of those. A source must not be inferred from the
merchant or spending label.

## Recorded figures

All sums describe recorded entries for an explicit period and filter scope, not
complete bank history. Date of last entry and date of last import are separate
facts; neither proves complete coverage. Net means recorded income minus spending,
not bank balance, net worth, or an amount guaranteed available to spend.

A balance-based What-if calculator is optional later work. It could take an
explicit available amount/date plus future assumptions; it is not a prerequisite
for planning. Historical reconstructed balances and ongoing reconciliation are
out of the core scope. Historical monthly income/spending/net need no balance anchor.

## Categories, labels, and insights

Each entry has one category bucket (Uncategorized allowed) plus optional labels.
Categories partition spending; labels express overlapping connections such as an
occasion or subscription. No mandatory category hierarchy. Sources stay optional
and secondary. Setup is skippable; recording never depends on organization.
[Categories and labels](specs/classification.md) owns management, assignment,
filtering, import-review drafts and overlap semantics.
[Local labeling rules](specs/labeling-rules.md) owns deterministic suggestions,
conflicts and explicit history application. [Reporting](specs/reporting.md) defines the
current Overview and Trends views. Monthly label spending uses the filtered Ledger.

## Imports and historical data

The importer supports the [example CSV format](specs/csv-import.md) and
[reusable import profiles](specs/import-profiles.md) for different layouts.
Add bank-specific adapters only when a demonstrated format cannot be mapped.
Preview and validate rows before an atomic commit. Develop format support
with wholly synthetic examples.

Prefer stable bank IDs scoped to the source. Track file/row provenance for repeat
files. Identical purchases can be legitimate: ambiguous overlaps and manual/import
matches need review rather than silent deletion. Matching preserves user labels
and notes. Batch-removal ownership and edited-entry protection are defined in
[import history](specs/import-history.md). Changing a source does not prove two
purchases are the same.

For spreadsheet history, import individual transactions separately from summary
figures. Including a subtotal alongside its transactions would double-count them.
See [spreadsheet preparation](specs/import-profiles.md#spreadsheet-preparation).

[Account backup](specs/data-portability.md#account-backup) restores one user's
financial data and import history into an existing login.
Per-user entry CSV export and restoration through import review are implemented.
Versioned per-user settings JSON supports empty-account restoration before CSV; full database recovery
remains a separate operational backup concern. See [entry export and reimport](specs/data-portability.md).

## Planning and versioning

A ticket describes one testable change. An epic groups related tickets around
a user outcome. A GitHub milestone can cover several epics. Keep the current
scope and sequence in [GitHub](https://github.com/PaulBliemegger/coinz/milestones)
and let milestone assignments carry the version so ticket titles stay useful
when plans change.

Review each epic on `dev` and record acceptance and outstanding checks in its
tracker. A development milestone can close without a package version bump,
tag or stable release. Identify a development build by its commit in Settings.

Choose the next stable version when preparing a release to `main`. It can
differ from the milestone name. Follow the [stable release procedure](deployment.md#stable-release-procedure)
and cover all changes since the last published release, including migrations
and rollback instructions.

## v0.2.0 release scope

The goal is to rely on Coinz for an ordinary month and recover from a mistake
or a failed upgrade. The following journeys define acceptance. See [verification status](development.md#verification-status) for outstanding checks.

- **Record quickly.** From Overview or Ledger, record two purchases entirely
  by keyboard, keeping the date and clearing the first purchase's details.
  Verify both appear exactly once. See [#31](https://github.com/PaulBliemegger/coinz/issues/31).
- **Keep existing categories.** Allow an [optional Category column](specs/import-profiles.md#optional-category-column)
  in CSV profiles so users can retain classifications from another tool.
- **Trust the month.** Review an overlapping CSV, keep two legitimate identical
  purchases and explain each duplicate warning, including capped candidate lists.
  Implement [explicit transfers and linked refunds](specs/manual-ledger.md#transfers-and-refunds)
  consistently across the ledger, reports and budgets.
- **Plan and check spending.** Copy a plan, adjust it, save it and trace a
  difference back to entries. Align the budget request size with documented
  plan limits so a supported plan can be edited and saved again.
- **Recover an account.** Add a versioned per-user backup with a preview and
  explicit replacement confirmation. Restore import history, duplicate evidence
  and budget links without changing credentials or another account. Keep Entry
  CSV and Settings JSON for portability. See [#23](https://github.com/PaulBliemegger/coinz/issues/23).
  Provide a local owner-operated password reset that invalidates existing sessions.
- **Upgrade safely.** Preserve data through versioned migrations by default.
  Verify a synthetic login and transaction survive a container restart in CI.
  Document how to [verify backups, recovery and restart behavior](deployment.md#upgrade-checklist)
  on a self-hosted installation.
- **Deliver a stable version.** Keep checked development images. Validate a
  deliberate version bump for main, smoke-test both architectures and publish
  a versioned image, digest, Git tag, GitHub Release and latest on success.
  Show version information in Settings and document pinned upgrades and rollback.

Keep intermittent
[first-request failures](https://github.com/PaulBliemegger/coinz/issues/16)
under observation until there is evidence to resolve them.

## After v0.2.0

Use Coinz for a full monthly cycle before expanding scope. Note which entries
need repetitive corrections, which figures are hard to explain and which tasks
feel slow. Choose the next improvement from those observations.

Larger-ledger import and export optimisation, recurring commitments, scenario
forecasting, richer comparisons, file-managed profiles and direct spreadsheet
integration remain deferred. No future release is committed to these features.

### Possible extensions

These are ideas to evaluate separately if a real need emerges.

- **Desktop use.** Try a standalone build with local storage and an optional
  connection to a self-hosted Coinz API. Keep the database local to the service.
  A public demo could use disposable synthetic data. Operating a hosted service
  for real finances would require a separate security, cost and support decision.
- **Household expenses.** Explore sharing selected expenses and reimbursements
  while keeping personal ledgers private by default.
- **Investments.** Planning contributions fits the monthly budget. Portfolio
  valuation, market data and performance tracking belong in a separate tool.

## Boundaries and maintenance

The supported setup is a browser and a private Docker Compose deployment.
Logins and user ownership remain required. Bank API sync, mixed-currency accounts, currency conversion, investments,
net worth, native apps, offline sync, household sharing, and public signup are
deferred. GitHub checks and multi-platform development and [stable image delivery](deployment.md#stable-release-procedure) are defined; private
deployment remains an explicit owner action. See [deployment](deployment.md) for image delivery/runtime operations and
[development](development.md#verification-status) for verification status.
Any incompatible upgrade needs a documented recovery path. Never reset data implicitly. Keep private runtime data inaccessible to the development
agent; [privacy requirements](privacy.md) take precedence over convenient debugging.

[Feature specs](specs/README.md) own detailed behavior and acceptance evidence;
[architecture](architecture.md) owns technical boundaries. Update them together
with changes, and split independent features rather than accumulating history here.
