# CSV import and duplicate review

Status: implemented; current verification limits are in the
[development guide](../development.md#verification-status). The checked-in examples use a synthetic layout. This extends the [manual ledger](manual-ledger.md)
with preview, duplicate protection and atomic import.
[Import profiles](import-profiles.md) define the implemented reusable mapping flow.

## First workflow

1. Open the dedicated Import CSV page from Overview, Ledger, or Imports. Choose a file and optionally choose or create a source.
2. Select a CSV and choose or create a profile. Map the example columns below, or
   use the explicit layout presets in the profile spec.
3. Preview dated income/expenses, validation errors, and duplicate candidates.
4. Select additions and explicitly match or keep any duplicates you want to include.
   Leave other rows for later, then import the selected subset.
5. Commit atomically and return to the transactions. Cancelling changes no entries.

Sources are optional. With an explicit source, stable IDs describe that export
stream rather than a global bank identity. A supplied source and every
matched transaction must belong to the authenticated user. Preview and commit
require authentication and CSRF protection; the server owns parsing, decisions,
and totals. Never trust submitted ownership IDs or preview totals.

## Example format

UTF-8 comma-separated CSV with a header and ordinary CSV quoting:

```csv
date,description,amount,external_id
2026-11-07,Example coffee,-3.50,nov-004
```

- `date`: a valid `YYYY-MM-DD` calendar date.
- `description`: nonempty text within the manual-entry limit.
- `amount`: signed decimal in the displayed account currency, dot separator, at most two fractional digits;
  negative means expense and positive means income. Reject zero, grouping,
  currency symbols, excess precision, and values outside supported integer cents.
  Parse exactly, without floating point or rounding.
- `external_id`: optional value; the header is present but a cell may be empty.
  IDs are scoped to the authenticated user and selected source.

Support quoted commas and CRLF/LF records through an established CSV parser.
Across standard, mapped and Entry CSV imports, quotes may open only at the
start of a field. Inside quotes, double a literal quote. Embedded line breaks
are valid. Only a delimiter, record boundary or end of file may follow a closing
quote. Reject unfinished quotes, including in the last column, before preview
or commit so one malformed record cannot absorb another.
Malformed structure or invalid required headers blocks preview; invalid data rows
show their record number in details and an actionable error. Invalid or unresolved
selected rows block commit; unselected rows can be left for later. Limits are 256 KiB of UTF-8 CSV and 1,000 data records,
shown in the upload flow. Import JSON requests are capped at 2 MiB to allow
escaping; other API routes retain their individual limits. For legacy API requests
without a profile, headers must appear in the listed order. Profile-based imports resolve selected headers by name. Dates, descriptions, amounts, and IDs are trimmed; external IDs
are limited to 200 characters. Record numbers begin at 2 after the header and
count CSV records, including quoted multiline fields.

The examples intentionally contain ordinary income and expenses only. Mark [transfers and refunds](manual-ledger.md#transfers-and-refunds) after import. Do not
infer them from descriptions or claim arbitrary bank exports are supported.
Labels are added to imported entries through a subsequent organization slice,
not embedded into this initial CSV contract.

## Duplicate review and provenance

- Reimporting the same file into the same source adds no entries. Preserve a file
  fingerprint and record provenance, scoped to the user/source. Different sources
  are separate streams; identical files there must not silently match each other.
- An already imported external ID with unchanged normalized bank fields is known.
  A repeated ID with changed fields is a conflict requiring review, not an update
  to a user's entry. Duplicate external IDs within one file also need resolution.
  The UI leaves conflicts out; correct the file to include them. The legacy explicit
  API `skip` action remains available and records permanent file/row exclusion.
- Identical date/description/amount with different stable IDs can be legitimate
  purchases. Preserve both. Do not collapse the two coffees in the demo. A row with
  a stable ID can still suggest an exact manual or ID-less match, provided the
  candidate has no accepted nonempty bank ID for the selected source.
  Choosing that entry disables it for other stable IDs in this review. A
  conflicting commit rolls back the entire batch. For two €5 records with IDs
  A and B and one matching manual purchase, match A and keep B. The ledger
  shows €10 and the same file then has two known records.
- Without a stable ID, use file/record identity only for an exact repeat. Exact
  normalized date/description/amount matches against existing entries (including
  original import evidence) are review candidates,
  not proof of duplication. Let the user keep a separate purchase or explicitly
  match an existing entry; unresolved selected candidates block commit. Offer up to 20
  candidate transactions in the same source or without a source, plus entries
  whose provenance already belongs to the selected source. When a 21st match
  exists, `more_candidates` is true. Show “more than 20” and keep review
  explicit. Only the displayed choices are valid match targets. Identical ID-less
  rows within one file still require keep/match review or exclusion for later.
  If identical valid rows mix blank and stable IDs, the blank-ID rows require
  review regardless of their position in the file; rows with distinct stable IDs
  remain eligible as separate purchases. Match choices refer to existing stored
  entries; rows in the current preview cannot be matched directly to each other.
  Keep a separate purchase or leave it for later; after importing one entry, a
  later preview can offer it as a match. Fuzzy matching is deferred.
- Matching associates import provenance with the existing transaction and retains
  its user-edited fields. Never overwrite category, labels, or notes. Deduplication uses
  original import evidence, not a user's subsequently edited description/amount.
  Matching retains the entry's current source too. Deleting an imported entry
  removes its associated evidence. Deleted entries become eligible for reimport,
  including the same file and bank IDs. Live entries still retain duplicate protection;
  identical ID-less purchases still require review when ambiguous.
- Persist enough normalized original row data, file identity, and record identity
  to explain a match. Do not log uploads or transaction contents. Avoid persisting
  the uploaded file itself when row provenance suffices.
- Revalidate ownership and duplicates when committing; repeat submissions or a
  concurrent import must not create another copy. Resolve all additions and
  provenance associations in one database transaction, or write none.

## HTTP contract

`POST /api/imports/preview` and `POST /api/imports/commit` accept JSON with
optional `source_id` (null/omitted means unspecified), `csv` (the decoded file text), optional `filename` (display basename),
optional `decisions` (default `[]`),
and optional `selected_records` (CSV record numbers). The UI always sends explicit
selection; an omitted selection retains legacy whole-file import behavior.
Neither endpoint stores the uploaded file itself. Commit stores a batch with
counts, display filename and entry associations; see [import history](import-history.md). Preview writes no entries/provenance;
creating a source is a separate explicit operation and survives cancellation.

Classification drafts and their validation are defined in
[categories and labels](classification.md#import-review-classification).

Profile IDs/revisions and review description overrides are described in the
[profile API contract](import-profiles.md#persistence-and-api).

Preview returns `{ rows }`, each with `record`, `date`, `description`,
`amount_cents` (exact cents string, empty if invalid), `external_id`, `error`,
`status` (`new`, `known`, `review`, `conflict`, `invalid`), `candidates`,
and `duplicate_reasons`.
Candidates expose the owned transaction's ID, date, description, and cents string.
Each reason has a `kind`. A `same_file_fields` or `same_file_id` reason carries
the other CSV record's number in `other_record`. `recorded_entry` indicates
candidate entries in Coinz. Conflict reasons identify a changed `recorded_id_conflict`,
an earlier interpretation of the same row (`recorded_file_row_conflict`), or
Coinz entry reference evidence (`same_file_entry_reference` or
`recorded_entry_reference_conflict`). A review can include both
`same_file_fields` and `recorded_entry`. The reasons describe the evidence
used to classify that row.

Commit reparses the CSV and rechecks duplicates under the SQLite write lock.
Each decision uses its CSV record number and an action:

```json
{"record": 2, "action": "match", "transaction_id": "owned-candidate-id"}
```

The other actions are `keep` and the legacy `skip`, without a transaction ID.
For explicit selection, only selected rows may carry decisions. Duplicate or unknown
selection/decision numbers are rejected. Selected new rows are added; selected review
rows need an explicit keep/match decision; known rows add nothing. Match IDs must
still be offered candidates. Invalid selected rows fail the entire mutation.

Unselected rows add no entry or skip evidence and remain available in a later
import. Known rows are counted across the file and may retain additional provenance.
An empty selection is a valid no-op for new rows. If selection is omitted, existing
whole-file validation and automatic inclusion of new rows apply.

Return `{ added, matched, skipped, known, excluded, income_cents, spending_cents,
latest_month, batch_id, rule_drafts }`. See [rule drafts](labeling-rules.md#rule-drafts-from-imports)
for eligibility and receipt actions. `excluded` counts non-known rows left out by explicit selection;
selected-addition totals are calculated by the server with checked integer cents.
The month is the latest newly added entry's month or null. The UI accepts older
receipts without rule drafts and refreshes the current view without changing its
period or source scope. Once the server confirms the commit, a receipt or refresh
error still reports the completed import and directs the user to history.
See [import history](import-history.md#review-and-removal) for reviewing an import
from its confirmation and removing entries before importing again.

## Review interface

Use [Suggested groups](labeling-rules.md#import-review-and-consistency) during
review to classify selected uncategorized entries that share a description
phrase. The same section explains how existing rules suggest classifications.

After a successful import, **View imported entries** opens Transactions scoped
to the entries newly added by that batch. Existing matched entries are not part
of that cleanup view. Preview and review work stays in the open tab when a
request fails. If the commit result is unknown, the review stays available and
asks the user to check import history before retrying.

Show **Possible duplicates** and **Missing descriptions** as actionable groups.
Show hard exclusions after additions as compact warnings with CSV row numbers.
Additional duplicates and exclusions use a disclosure. Already-imported rows
remain collapsed. Duplicate rows stay together as their
decisions change. A same-file field match names the other CSV row and explains
that the flagged row has no mapped ID or that its mapped ID cell is blank.
Repeated mapped IDs name the other CSV row, or explain that the ID was imported
with changed fields. When the profile leaves IDs unmapped, the duplicate group
explains that stable IDs can be selected in **Map columns** and that CSVs without
IDs are supported. If same-file and recorded history evidence apply, show both.
Compare the import row with the existing entry when there is
one identified candidate, or list candidate dates, descriptions, and amounts
in the decision control when there are several. **Leave for later** is the
default and skips the row. **Already recorded** links it to the chosen existing
entry. **Keep as a separate purchase** selects it as an addition.
New rows eligible for addition start selected. Invalid rows, conflicts, and
rows needing a description are left out. Description eligibility and editing
are defined in the [profile spec](import-profiles.md#description-editing).
Select-all affects only eligible new or explicitly kept rows. Matches are
counted separately from additions. The Import button counts selected transactions,
including explicit Keep decisions. Transfer suggestions and category conflicts
precede ordinary rows. More than 25 ordinary additions share a disclosure that
preserves selections. With 112 ready rows, eight undecided duplicates and four
missing descriptions, deselecting one ready row changes Import 112 transactions
to Import 111 transactions.

Selectable rows use the same round checkbox, whole-row highlight, and flip-in /
fade-out feedback as Entries. Clicking a row's noninteractive content toggles
inclusion. Native checkbox/Space remains available; duplicate decisions and
Import details disclosures never toggle selection. Busy, known, invalid,
conflicting, or unresolved rows cannot be selected through row clicks. These
visual controls do not change duplicate decisions or import eligibility.

The workspace uses page scrolling. Selection totals, counts, and the import
action stay together and stick to the bottom on wider screens. On phones and short viewports they
follow the rows so they do not cover the review. Show how many rows will be left for later. Keep descriptions
and amounts prominent, dates secondary, and record/bank IDs in expandable details.
When every row is already imported or all rows are excluded, explain why
and offer **Done**. If nothing is selected for other reasons, offer
**Finish without importing**. These actions create no history batch. Importing
requires at least one selected addition or match.

## Acceptance examples and evidence

Fixtures: [demo.csv](../../examples/imports/demo.csv) and
[demo-overlap.csv](../../examples/imports/demo-overlap.csv).
They contain wholly synthetic merchant-style descriptions, salary and freelance
income, recurring bills, groceries, leisure and a September Salzburg trip. The
[workflow walkthrough](../../examples/imports/README.md) suggests local rules and
classification checks. Dates and IDs are fixed; these fixtures do not assert
complete real-world history or include transfers/refunds. Use a fresh synthetic
source when replacing imports of the older 16-entry demo: this version uses new
`demo-v2-` IDs and does not replace old entries.

| Scenario | Expected result |
| --- | --- |
| First demo import into a fresh source | 106 entries across September–November, with both identical coffees on each monthly coffee date retained |
| Same demo preview without an ID mapping | One coffee row per same-day pair needs review; each reason names the other CSV row |
| September 2026 totals (37 entries) | Income €2,400.00; spending €1,914.33; net €485.67 |
| October 2026 totals (34 entries) | Income €2,400.00; spending €1,704.48; net €695.52 |
| November 2026 totals (35 entries) | Income €2,585.00; spending €1,596.88; net €988.12 |
| Exact repeat into the same source | No additions |
| Overlap file after demo | Three known rows and one new €16 cinema expense |
| November after overlap | Spending €1,612.88; net €972.12 |
| Same bank ID with changed amount | Conflict names the ID already imported with different fields |
| Mapped ID repeated in the CSV | The reason names the other CSV row; a named source excludes the conflict, while a source-less import offers review |
| Blank ID and a similar manual entry | Review explains the recorded match; explicit match or keep separate |
| Two identical blank-ID coffees and one on a different date | The second same-day coffee shows the related row and blank ID; the other two start selected. Choosing **Keep as a separate purchase** imports all three |
| Identical rows with blank and stable IDs, in either order | Blank-ID row needs review; distinct stable-ID rows remain eligible; unresolved selected rows reject the entire commit |
| Invalid date/precision selected | Reject all selected writes; unselected invalid rows may remain for later |
| Malformed CSV | Actionable error; no commit |
| Import just one of two valid rows | Other row remains available on repeat; no skip provenance |
| Cancel, cross-user source/match, or failed commit | No entries or provenance written |

The small fixed import fixtures in `backend/tests/fixtures/` retain focused legacy
regression examples. The public expanded demo is tested separately through rules,
all three monthly reports, duplicate coffees, exact repeats, overlap and isolation.

Parser regression coverage is in `backend/src/imports/parse.rs`; temporary
SQLite/API scenarios are in `backend/tests/ledger/imports.rs`, including edits/deletion,
manual matching, conflicts, mixed blank/stable IDs in either order, selected-row
exclusions, atomic rollback, CSRF, two-user isolation, request limits, and concurrent
submissions. `frontend/tests/import-selection.test.ts` covers exact selected totals,
explicit match decisions, and leaving rows for later without permanent skips.
`frontend/e2e/ledger.spec.ts` defines desktop/phone preview, selected-subset,
repeat-preview and reimport journeys with batch removal, plus synthetic screenshots.
No private exports or running private app are needed.

## Deferred

Bank-specific adapters, Excel, automatic transfer/refund detection and richer reports
remain separate work. [Local labeling rules](labeling-rules.md) are implemented. YAML profile sharing is deferred in the profile spec.

## Imports without a source

Optional source is collapsed by default; file/profile mapping and import review
work without creating a source. Imported entries then have no source. History and
provenance display Not specified. The application does not create a hidden source.

Exact file/record evidence is scoped to the authenticated user and optional source,
so a repeat with the same scope adds nothing. For a different source-less file,
bank IDs are not trusted as global identifiers: exact field matches against owned
entries are review candidates, and changed/unrelated fields do not silently
conflict just because an ID was reused. Explicit Match/Keep resolves ambiguity.
Duplicate IDs within a source-less file require review; named sources retain their
existing stable-ID conflict semantics. Choosing a different source changes the
provenance scope and may require duplicate review rather than proving identity.

The schema permits null import sources with owned evidence, interpretation
snapshots, batch memberships and edit baselines. A non-null internal scope key
makes source-less file/row uniqueness explicit in SQLite. Integration cases cover
first import, exact repeat, cross-file ID reuse/review, manual matching, history,
two-user isolation and deletion/reimport triggers. The
source-less desktop/phone journey verifies profile/file review and commit with
Optional source left closed.
