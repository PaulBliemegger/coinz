# Data portability

Status: Account backup, CSV and versioned settings JSON export/restoration implemented in source. See the [development guide](../development.md#verification-status) for current checks.

## Currency compatibility

Account backup and Settings JSON version 1 exports include a top-level
`currency` code. Entry CSV includes it on every row. Legacy JSON without the
field and the original nine-column Entry CSV mean EUR. Preview and commit
reject a different currency, including mixed CSV rows, before changing data.
For a new account choose the matching currency before restore. Replacement
never changes the destination currency or unlocks it. Browser date and number
preferences stay out of these files.

## Account backup

Use **Settings → Account backup** for a complete recovery copy of the signed-in
account, including original import evidence. The UTF-8 JSON contains private,
unencrypted data. Protect it like a bank export. It excludes usernames, passwords,
sessions, raw uploads, browser-only preferences and unsaved drafts. Only restore
a file you trust. Validation cannot establish authenticity.

1. Download the current account backup if you want to keep a recovery point.
   Close other tabs and finish any import. On a new installation create a login.
2. Choose **Restore an account backup**, select a file and preview it. Review
   destination and incoming entry counts, sources, classifications, profiles,
   rules, budget months, receipt links and batch counts. Cancel changes nothing.
3. Check the replacement confirmation and choose **Replace account data**.
   This replaces all saved financial data and setup, even for an empty backup.
   It clears drafts in this tab. The destination login and other users stay intact.
   A changed account or file requires a new preview. Never retry a disconnected
   restore without first checking the account.

Authenticated `GET /api/exports/backup.json` returns a no-store attachment with
`format` equal to `coinz-backup`, version 1 and a `data` object. Each collection
is required. Fields are strings or null, including exact signed integer-cent
strings and calendar dates. The [v1 manifest](../../backend/src/backup/store.rs)
covers entries, transfer marks, refund links and assignments, setup and onboarding, profiles and rules,
monthly plans and receipts (including outstanding portable references), import
records, original interpretations, batch memberships and portable aliases.
Local IDs are relationship keys. Restore assigns fresh destination IDs, keeps
edit baselines and advances revision guards against stale drafts.

Both POSTs require authentication and CSRF. Send the JSON text as `file` to
`/api/backup/preview` for validation and counts. Send the identical text, returned
`token` and `confirm_replace: true` to `/api/backup/restore` for atomic replacement
(204). Files above 32 MiB are rejected in full. Setup uses the same item limits
as Settings JSON. Invalid references, versions, duplicate keys and inconsistent
batch ownership fail without replacing data. A failed write rolls back.

[Recovery tests](../../backend/tests/ledger/backup.rs) exercise two populated
accounts, stale previews, rollback, large cents, receipt links, corrected source
evidence, edited batch members and repeat imports. The [browser journey](../../frontend/e2e/backup.spec.ts)
covers download, cancellation, stale state and explicit confirmation.

## Workflow and scope

**User menu → Settings → Export and Restore → Download Entry CSV** downloads
`coinz-entries.csv` containing every
entry owned by the signed-in user, across all dates, filters and pages, including
future-dated entries. It is a snapshot of recorded entries, not proof of complete
bank history. Empty ledgers produce the header only.

Use **Restore Entry CSV** in the same section, choose the downloaded file, then
**Review entries**. This opens the shared CSV review with an Entry CSV picker.
It accepts the complete Coinz header and prompts users with a bank file to use
**Import CSV** in Transactions instead. That general importer still recognizes
Coinz files. Coinz files skip bank profiles, column mapping and source selection.
Review shows each row's saved category, labels
and optional source. Select additions and resolve duplicate candidates using the
existing import decisions. Confirmation is atomic and creates a new import batch.
Cancelling preview writes nothing. Sources and classification names are created
only for committed additions, inside the same transaction.

Exports/restores support up to 50,000 entries and 16 MiB of UTF-8 CSV. Export fails
explicitly above either limit and never returns a partial snapshot. Ordinary
bank CSV limits remain 1,000 rows/256 KiB. The restore endpoints allow a larger
JSON envelope for escaping; parsing still enforces the CSV byte/row bounds.

## CSV contract

UTF-8, comma separated, standard CSV quoting, with this exact header order:

```csv
date,amount,description,category,labels,source,entry_ref,source_ref,origin,currency
```

- `date`: ISO calendar date. `amount`: signed account-currency decimal with a dot and two
  fractional digits on export. Import uses exact integer cents and rejects zero,
  grouping, excess precision and overflow. No float conversion or rounding.
- `description`: the saved text, including quoted commas, quotes and line breaks.
- `category`: saved name, or empty for Uncategorized. `labels`: a JSON array of
  saved label names inside the CSV field, preserving separators and punctuation.
  Duplicate label names are invalid. Labels are sorted for deterministic output.
- Entry CSV, Settings JSON and account backup use lowercase, hyphenated UUIDs
  for portable references. Compact or uppercase variants are invalid. This
  ensures accepted entries and sources can be included in a complete backup.
  Category names follow ordinary creation rules, including the reserved
  Uncategorized fallback after trimming and ignoring case.
- `source`: saved name, or empty. `source_ref`: UUID reference, or empty with the
  source. Distinct references preserve distinct sources even with identical names.
  A source-less entry remains source-less. Existing source-reference/name
  conflicts reject the commit; names alone never merge sources.
- `entry_ref`: UUID reference preserving each entry's identity, including valid
  identical purchases. `origin`: `manual`, `csv` or `unknown`, preserved on restore.

References resolve only within the authenticated user's namespace. They do not
authorize access or copy internal user IDs. A fresh installation generates its
own entry/source IDs and remembers portable references. Subsequent exports keep
those references. Native references are never treated as bank-issued IDs.

Missing category/label names are created as active items using the default sage
colour. Existing names resolve case-insensitively within the same kind and keep
their current spelling, colour and archived state. Saved assignments to archived
items can be restored without unarchiving those items. CSV restores assignments;
unused vocabulary and its colour/archive settings are preserved by settings
JSON. Import rules do not reinterpret the saved classification. Edit restored
entries normally afterward; the native review does not offer classification or
description overrides. Matching an existing entry retains all its current fields.

There is no CSV format version or manifest initially. Explicit conversion scripts
are acceptable for a future breaking change.

## Duplicates and conflicts

The shared import preview, selection, match/keep choices and serialized commit
remain in use. Portable references add native identity ahead of ordinary exact
candidate matching:

- Restoring an unchanged snapshot again adds no copies, including after the file
  is reordered or exported from the restored installation.
- Two identical purchases with different references survive an empty-install
  restore. Repeated references within one file conflict rather than being silently
  discarded.
- A known reference whose current fields/classification/source differ conflicts;
  restoration never overwrites or deletes local edits. Leave it out, reconcile
  the file deliberately, or use a fresh destination.
- An unknown reference with an exact existing candidate requires ordinary review.
  Keep it as a separate purchase or match an owned candidate. Matching attaches
  the reference without changing the existing entry's fields.
- Invalid selected rows, unavailable matches, ownership violations and failures
  roll back entries, new source/classification names and import evidence together.
  Unselected rows retain the existing import semantics.

`GET /api/exports/entries.csv` requires a session and returns a no-store CSV
attachment. `POST /api/imports/restore/preview` and `/commit` use the existing import
request/response types and require session authentication and CSRF protection.
The parser also recognizes this format through the ordinary preview/commit routes
when it fits their smaller request envelope. No bank profile or single source may
be supplied for a coinz snapshot. Preview creates no persistent data.

## Entry copies, setup and full recovery

CSV exports signed entries with their effective category. It omits transfer marks and refund links. Restoring to a fresh account treats those entries as ordinary credits and debits. Use [account backup](#account-backup) for recovery.

CSV does not preserve original bank import evidence, duplicate decisions, batch
history, profiles, rules, budgets, unused classifications, user accounts, password
hashes or sessions. It is a portable entry copy, not a full application backup.
Later overlapping bank files may require review again, especially for edited
bank descriptions. Credentials must be created independently on a fresh install.

Settings JSON preserves setup separately; restore it before entries, as described
below. CLI portability and full database backup tooling remain deferred. The existing private SQLite
recovery procedure is in the [deployment guide](../deployment.md#updates-and-recovery).

## Moving from dev 281dd86

Keep private exports outside the repository and agent context. Use only
[synthetic fixtures](../privacy.md) for development.

Use [the clean database procedure](../deployment.md#upgrades-that-require-a-clean-database).
Restore version 1 Settings JSON first and the nine-column Entry CSV second
into an empty EUR login. Together they preserve the classification catalog
(including unused items, colours and archive flags), classification setup
completion, sources, layouts, rules and monthly plans described under
[Settings JSON](#settings-json). Each added entry keeps its date, exact amount,
description, origin, source, assigned category and labels. Portable references
reconnect receipts and distinguish sources with identical names. Check that
no receipt is outstanding before relying on totals.

The pair excludes credentials, sessions, onboarding progress, browser preferences,
original import batches, bank identifiers, duplicate evidence, edit history,
transfer flags and refund links. Local IDs and revisions are regenerated.
The destination applies its own currency lock when financial data is restored.
A CSV alone cannot recover catalog metadata, unused items or plans.

The [legacy fixture test](../../backend/tests/ledger/portability.rs) previews
and commits both exports from `281dd86`. The €42.01 Salary entry retains
archived Dining and the Trip label. Its rule and budget references resolve to
the restored items, and the income receipt reconnects. Re-export matches the
legacy fields after accounting for new classification IDs and explicit EUR.

## Acceptance evidence

Synthetic tests in `backend/tests/ledger/portability.rs` cover a 1,005-entry round trip into
an independent temporary installation, two years, exact large money values,
quoted/multiline descriptions and label punctuation, identical purchases,
source-less entries, equally named distinct sources, origin/classification
assignments, repeat and overlapping restores, local-edit conflicts, authentication,
CSRF, two-user isolation, explicit matching and atomic failure. Parser tests in
`backend/src/imports/portable.rs` validate money, names, references and JSON labels.
`frontend/e2e/portability.spec.ts` defines desktop/phone download, preview, restore
and repeat-preview journeys.

## Settings JSON

**Settings → Export and Restore → Download Settings JSON** downloads `coinz-settings.json` for the
signed-in user. Download both this file and the entry CSV before a deliberate
reset. It is a separate snapshot; avoid editing the ledger/setup between downloads.
Neither file contains credentials, sessions or original import history.

The JSON root has `format: "coinz-settings"` and integer `version: 1`. Unknown
versions, fields and malformed references reject restoration. Names and layouts
use the same limits as their ordinary editors. Persisted budget amounts are
nonnegative integer-cent **strings**, preserving exact i64 values.

Settings JSON preserves category and label names, colours, archive state and
classification setup completion. It includes all sources (even distinct sources
with identical names), CSV profile names and complete layouts. Rules retain
conditions, source restrictions, actions, enabled or paused state and pause
explanations. Monthly plans retain savings, category targets (including explicit
zero), expected-income names, amounts, completion flags and portable receipt
references. Runtime IDs and editor revisions are regenerated.
References in the file are local relationship keys, never ownership credentials.
Settings JSON and full account backups preserve the rule action `mark_transfer`.
Version 1 files without this field restore it as false. Entry CSV still omits transfer status.

Paused rules left without actions after target deletion are preserved for repair.
Single-column profiles from earlier version 1 exports still restore. A snapshot
with multiple description columns requires a release that supports the
[extended profile layout](import-profiles.md#persistence-and-api).

Restore is intentionally limited to an **empty account**: no entries, sources,
classifications, profiles, rules or budgets. A dismissed setup prompt alone does
not block restoration. Use a new account/installation rather than deleting live
setup to satisfy this restriction. Merging/replacing existing settings and repeated
restoration into a populated account are deferred. Nothing is silently overwritten.

The section explains the empty-account requirement before the file picker,
including that an empty ledger can still contain setup, and gives the restore order.
Choose **Settings JSON file → Preview settings** to validate the complete file
and see counts. Cancel writes nothing. **Restore settings** validates again under
a SQLite write lock and commits all setup together. Setup added after preview
blocks the commit. Then restore the corresponding CSV through **Restore Entry CSV**.
The shell refreshes source/classification choices after successful restoration
and clears the file picker, allowing the same file to be selected again.
The [account setup walkthrough](onboarding.md#restoring-settings) reuses the same
preview and empty-account guard and records restore progress with the settings.

Expected-income receipt references wait in owned staging records until the
corresponding CSV entry is added or explicitly matched. Reconnecting updates
budget and entry revisions and participates in the CSV transaction. A receipt
already assigned elsewhere rejects that restore; it is never silently reassigned.
Missing receipts remain visible as a budget warning and block saving that month's
plan, preventing a partial restore from discarding links. Exporting settings again
preserves outstanding references. Existing ineligible links caused by earlier
ledger edits remain linked and use the ordinary invalid-receipt reporting rules.
Restore the complete CSV before relying on budget figures. This first version has
no UI for dropping unrestored receipt references; use the matching CSV or start
a fresh restore with a deliberately corrected synthetic/conversion file.

`GET /api/exports/settings.json` requires authentication and returns a no-store
JSON attachment. `POST /api/settings/restore/preview` accepts the settings JSON
root and returns category, label, source, profile, rule, budget and receipt-link
counts. `/commit` accepts the same JSON and returns 204 on success. Both POSTs
require CSRF/Origin validation. Files/requests are limited to 8 MiB; export fails
rather than truncating. Limits are 10,000 classifications/sources/rules each,
1,000 profiles and 1,200 monthly plans; each plan retains the ordinary editor's
500 category / 100 income / 500 receipts per income bounds.

Synthetic integration tests cover independent-install round trips, two-user
isolation, settings/CSV source identity, archived vocabulary, paused/actionless
rules, exact large amounts, explicit zero targets, deferred receipt reconnection,
preview cancellation, stale destination checks, invalid versions/references and
atomic rejection. `frontend/e2e/settings-portability.spec.ts` defines desktop/phone
both downloads, unsupported-version rejection, preview cancellation, setup-only
account rejection and a settings-then-entries round trip. The round trip checks
the archived category assignment, source and exact entry amount.

### Label colour compatibility

Settings JSON and account backup version 1 preserve the exact named colour for
each label, including archived labels. Existing version 1 files with the
original five identifiers still restore. Older builds reject a file that uses
a newly introduced colour. A binary predating migration 0003 cannot open the
upgraded database. To roll back, use a pre-upgrade database backup. Entry CSV
carries label names. A name matched to an existing label keeps its colour, and
a new label created by the CSV importer uses Sage.
