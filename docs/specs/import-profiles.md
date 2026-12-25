# CSV import profiles

Status: implemented, including the [optional Category column](#optional-category-column). See [verification status](../development.md#verification-status)
for executed checks and environment limits.
This is the authoritative profile workflow and parsing contract. The
[CSV import spec](csv-import.md) owns shared duplicate, provenance and commit rules.

## Spreadsheet preparation

Prepare a separate export with one header row and one transaction per row.
Remove titles, repeated headings, subtotals and summary rows before import.
Use a supported date and amount format. Compare row counts and monthly totals
with the original before importing more history.

Ordinary profiles map date, amount, description and optionally a transaction ID and Category.
An unmapped column has no effect. Assign categories
in review or use the [Coinz Entry CSV contract](data-portability.md#csv-contract)
for data already converted to that format.

## Optional Category column

Choose an optional **Category** column in guided mapping or the saved profile
editor. Missing or null `layout.category` leaves the mapping off, so existing
profiles and settings files remain valid. Category-name translation stays outside Coinz.
The profile stores only the source column name.

For nonblank cells, preview returns the trimmed `csv_category` and an optional
`csv_category_id`. Commit repeats the owned lookup under the write lock.
An unresolved addition requires `category_confirmed` with an active category
or explicit null. A changed unconfirmed match requires review again.

- A trimmed, case-insensitive match to an active category owned by the importing
  user preselects it on additions. Show the choice in the existing editable
  review. Manual decisions take precedence over the CSV, then category rules.
  Blank cells follow the existing rules. Label suggestions remain independent.
- Show unknown or archived names for explicit review. Never silently create
  categories or discard a supplied name. Allow the existing picker or an explicit
  Uncategorized choice. Preserve existing assignments on matches and repeat imports.
- Reuse [import-review classification](classification.md#import-review-classification)
  for ownership, selection, cancellation and atomic writes. Category values
  do not change duplicate identity. Keep native Entry CSV restoration separate.

Synthetic acceptance example: import two purchases with category cells
` groceries ` and `Travel`. With only Groceries active, the first is preselected
and the second needs review. Correct Travel, commit, and confirm a repeat import
preserves both decisions. Also cover blank cells, a foreign user's category,
an archived category, a manual override and a profile without the new column.

## Goal and agreed scope

Users can import different CSV layouts by creating reusable import profiles,
without needing a separately programmed adapter for each bank or exporter.
A profile maps CSV columns to transaction fields and describes how to interpret
their values. After choosing or confirming a profile, the user continues to the
existing import overview for validation, selection, and duplicate review.

The first version uses one signed amount column. Separate debit/credit columns
are deferred. File-managed YAML profiles are a desired later capability for
sharing and declarative setup without the UI; see [file-managed profiles](#deferred-file-managed-profiles).
They are not required for the first version.

## Description and saved entries

Use one **Description** field, following the saved-entry requirements in the
[manual-ledger spec](manual-ledger.md#entries-and-reporting). Map one or more
CSV columns, such as Counterparty and Booking detail. The importer trims each
value, skips blanks, and joins the remaining values with ` — ` in profile order.
For example, **Example Shop** and **Order 123** become **Example Shop — Order
123**. A single nonblank value appears on its own.

Date, Amount, and at least one Description column are required. If every
selected description value is blank or the result exceeds 200 characters, add
or edit the description in review before importing the row. The original combined
description remains matching evidence. See [description editing](#description-editing).

Source remains separate provenance identifying an export stream.

## Import workflow

1. Start an import, select a CSV, and choose or create a source as today.
2. Choose an existing named profile or create a new one within the import flow.
3. For a new profile, show the CSV headers with sample values. Map Date, Amount,
   one or more Description columns, and an optional stable external transaction
   ID. Unmapped columns are ignored. Blank descriptions can be supplied during
   entry review.
4. Show representative interpreted rows so the user can verify dates, amounts,
   income/expense signs, and text. The user explicitly confirms the profile
   layout and interpretation and saves it with a name for reuse.
5. Continue to the existing import overview. Allow inline description editing,
   including supplying blank descriptions. Mapping confirmation alone never
   imports transactions. Use the existing validation, selected-row totals,
   duplicate decisions, and final import action.

An existing profile avoids repeating column setup, but its mapping must be checked
against each new file. Missing or ambiguous mapped columns require correction
before proceeding. Data errors in individual rows remain visible in the overview;
they do not require discarding otherwise valid rows.

Allow returning from the overview to correct the mapping. Recompute the preview
and clear row selections and duplicate decisions that depended on the previous
interpretation. Cancelling writes no transactions or import evidence. Explicitly
saved profiles and separately created sources may remain, like today's source
creation; make this clear in the flow.

## Profile behavior and parsing scope

Profiles are reusable by their owner across imports and sources with the same
layout. The profile describes a format, not an account identity. Choosing a
different profile must not bypass source-scoped duplicate protection.

Save named profiles persistently for the authenticated user. Reusing a compatible
profile goes directly to entry review; checking or changing its mapping remains
available. Distinguish saving a new profile from explicitly saving changes to an
existing one, and preserve its stable identity when updating it. The Imports tab also supports creating, editing and deleting profiles
independently of an import; see the editor below.

Implemented parsing scope:

- UTF-8 CSV with a header row, ordinary quoting, and comma or semicolon delimiters.
  At most 100 named columns; header names are at most 200 characters.
  Headerless files, preambles, and other encodings can be later extensions.
- Map columns by header rather than position so reordered columns still work.
  Do not silently choose between duplicate header names.
- Store one explicit date format: `YYYY-MM-DD`, `DD.MM.YYYY`, or
  `DD/MM/YYYY`. Do not guess the meaning of an ambiguous date per row.
- Store an explicit dot or comma decimal separator, and no grouping, dot, comma,
  or ASCII-space grouping (different from the decimal separator). Grouped whole
  numbers have 1–3 leading digits and groups of exactly three digits. No currency
  symbols, exponent notation, or plus prefix are accepted. For example, `-1.234,56` can
  mean an expense of EUR 1,234.56 under the appropriate settings. Parse exactly
  into integer cents; reject excess precision instead of rounding.
- Use the agreed signed amount column: positive income and negative expense.
  Preview the interpretation before confirmation. Zero remains invalid.
- Allow an optional external-ID mapping so supported exports retain today's
  stable-ID duplicate protection. Profiles without IDs use existing review rules.

No custom scripts, arbitrary formulas, or bank-specific code are needed for this
first mapping flow. Automatic format detection may suggest settings later, but
explicit confirmed settings define interpretation. Bank amounts use the displayed account currency independently of browser formats.
Profiles do not add currency conversion or make mixed-currency exports valid.

## Profile editor in Imports

Imports leads with history. **Saved profiles** jumps to the profile editor
and list below the history card.
List owned profiles with their names, primary mappings and reading presets. **New
profile** and **Edit** open an inline form for the name, exact CSV header names
and reading presets. Use **Add description column** to enter additional headers in
order. Header spelling, spaces and capital letters matter. Coinz checks file
compatibility at import time.

Saving creates a profile or updates its stable identity with revision checking.
It creates no entries, provenance or import-history batch and never rewrites past
imports. Cancel/Escape discards the local form. Unsaved fields survive list refresh;
a stale save is rejected and asks the user to cancel, reload and reopen the latest
profile. A successful save updates the local catalog; the import picker loads saved
profiles on opening. Confirming **Delete** removes the saved mapping. If it changed
since the list was loaded, reload it before deleting. Earlier imports and
transactions keep their original interpretation.

## Existing guarantees and profile changes

The [CSV import spec](csv-import.md) remains authoritative for source ownership,
duplicate review, selected subsets, atomic commit, provenance, user-edit
preservation, and upload limits. Its fixed example header/parser contract remains
available for legacy API clients that omit a profile. The UI uses saved profiles
for both example and mapped CSVs.

The backend validates the mapping and reinterprets the file at commit using the
same confirmed settings as the preview. A profile change between preview and
commit must require a fresh preview rather than silently changing the result.
Changes to a saved profile affect future imports, never historical transactions
or the original evidence explaining prior imports. The same source/file/record is
known only when its original normalized date, description, cents and external ID
agree. A changed interpretation is a conflict,
left out in the UI; check the mapping or correct the file. A new file with an
existing external ID and changed original fields also conflicts. Changing profiles
never creates another export stream. ID-less rows in different files retain the
existing exact-field candidate rules; mapping cannot prove identity after arbitrary
changes to those fields. No conflicting row overwrites an entry or its evidence.

Profiles and all profile operations are scoped to the authenticated user.
Sample transaction values belong to the current preview, not to the reusable
profile definition. Keep uploads and financial contents out of logs.

## Approved interaction design

The import workspace uses Guided selection on a dedicated page. The file-free
profile editor is available in the Import profiles card in Imports.

### File and profile

- After file selection, check saved mappings against the headers read with each
  profile's saved delimiter. A profile matches when every mapped header appears
  exactly once, including all description columns and any mapped external ID or Category.
  Preselect a single match unless the user already chose a profile or opted to
  create one. List multiple matches without choosing between them. The user can
  always create a new mapping. This check uses saved parsing settings and does
  not infer a source or guarantee that values parse. Review shows the interpreted
  entries before import. Native coinz exports bypass profile suggestions.

- Keep the selected file and source visible as context. Source and profile are
  separate choices; a layout can be reused for more than one source.
- Offer a saved-profile selector, a compact mapping summary, **Check column
  mapping**, and **Create a new profile**. Validate the saved mappings against
  the new file before enabling direct continuation to review.
- Use three clear stages: **File & profile**, **Map columns**, **Review entries**.
  Existing-profile imports need not repeat the mapping step. From review, use an
  earlier stage to inspect the file or mapping. Return to the draft while the file,
  source, and profile revision still match. Confirm before saving a mapping or
  starting a replacement review that would clear selections and drafts.

### Map columns

- Show a real CSV table with headers and representative original values. Display
  empty cells explicitly and identify that the table shows a sample, not all rows.
- Above the table, show three field controls: Date, Amount, Description, each with
  its assigned CSV headers or **Choose column**. Clearly mark the current field
  and progress, for example **1 of 3 mapped**.
- Prompt **Choose the Date column**. Activating a header assigns it and advances
  to Amount, then Description. Select Description headers in display order and
  select a mapped Description header again to remove it. Remove a missing or
  ambiguous Description header using the action above the table.
- Give Date a blue tint, Amount an ochre tint, and Description a plum tint,
  shared by their numbered field controls, header badges and column highlights.
  Keep text labels and active-field outlines so colour is never the only cue.
  Use a wider desktop mapping workspace with separated reading/preview panels;
  stack compact field summaries and panels on phones. A mapped field shows a first-row example when available. Selecting a column configures a mapping,
  not an import-row selection.
- Keep the CSV table connected with vertical column borders. Available headings
  show the mapping action for the active field. Hovering or focusing a heading highlights its
  whole column; native keyboard focus remains visible. On phones, keep these
  interactive headers visible and clickable inside the horizontally scrollable
  sample table; do not transform the sample into headerless cards.
- Allow direct remapping by activating any of the three field controls. Show
  when the mapping is complete and keep Description active for further selection.
- Place date, decimal/grouping, and delimiter settings in an expandable **Reading
  the values** section. Keep sign conventions and account currency visible when
  those settings are open. Interpretation remains explicit, not guessed per row.
- Show a separate **Entry preview** with interpreted descriptions, dates, and exact
  amounts; the original CSV table stays unchanged. Surface row problems without
  requiring the user to fix every row before reaching review.
- Place the profile name and **Save profile & review** action at the bottom; use
  explicit save-changes wording for an existing profile. Required mapping or
  structural errors block continuation; individual bad/blank cells go to review.

### Review and responsive behavior

Use the existing attention-first import review and persistent bottom action. Show
blank descriptions as an actionable **Add description**, not invented saved text.
Valid rows remain selectable while other rows are left for later. The bottom
summary names additions, matches, selected income/spending, and rows left out.
Description editing follows the next section.

Changing a mapping invalidates dependent preview choices and draft descriptions.
Warn before discarding them, with an in-place choice to continue changing the
mapping or keep reviewing. Recompute the preview before final import.

Follow the existing [design philosophy](../design.md): cream/warm-brown surfaces,
terracotta primary action, serif heading, compact readable rows, and native
controls with visible keyboard focus. State labels accompany color. On phones,
the table can scroll horizontally inside its own region; mapping controls, active
prompt, errors, and primary action must reflow without page-wide overflow or tiny
text. Support header activation by keyboard and comfortable touch targets.

## Description editing

Prefill Description from the selected CSV columns and allow adding or changing it
inline in import review. A user can replace **Example
Cafe** with **Lunch with Sam**, or leave the imported name as it is. Existing inline
entry editing provides the same opportunity after import. This does not require a
second user-facing text field or a general spreadsheet editor.

Most imported rows should already have useful text and need no typing. A blank
description must be supplied before adding a row; it cannot be deferred until
after an otherwise undescribed entry is saved. A nonempty description may always
be refined after import. Activate descriptions directly; show a small native
input with Save/Cancel and Escape to cancel, following the ledger's editing style.
Do not save on blur or turn the raw CSV table into a spreadsheet editor.
Finish or cancel open description editors and draft-to-match confirmations
before the final import action. Navigation controls are disabled while a profile
save or import commit is pending.

Draft descriptions apply to new additions only at final commit. Preserve the
normalized original row as matching evidence; a
user's description edit must not change file/bank identity or defeat repeat-import
detection. Matching an existing entry retains its user-edited fields; do not use
a draft description as an implicit update to a matched entry. When changing an
edited row to a match, explicitly show that the existing entry's description is
kept and disclose any draft text being discarded. The server revalidates draft
descriptions along with selection/ownership and commits all selected writes
atomically; preview edits alone do not write ledger entries.

## Deferred: file-managed profiles

File-managed YAML remains a desired later capability for sharing layouts and
providing setup without the UI; no loader or reconciliation exists today.
Versioned definitions would need stable keys, idempotent whole-file validation,
explicit file-managed versus editable-copy ownership, and user/source availability
rules. Invalid updates must preserve the last valid setup, and profile changes
must never reinterpret stored import evidence. Shareable definitions must exclude
sample rows, credentials and private user/source bindings. Exact paths, reload
behavior and template-sharing policy remain undecided.

Keep these constraints when the deferred workflow is designed:

- Deployment tooling supplies definitions through a read-only mount; coinz does
  not clone repositories, hold Git credentials or run a reconciliation controller.
- Stable keys are independent of display names. Reject ambiguous key collisions
  before activating any update.
- File-managed profiles are read-only in the UI. Users can create editable copies;
  later file updates must not overwrite those copies or grant another user's data
  through shared templates or private bindings.
- Removing a definition makes it unavailable for new imports and never deletes
  imported entries. Stored interpretation snapshots remain unchanged.
- UI-created layouts should be exportable using the same future portable layout
  schema, without financial sample values or credentials.

The implemented [settings JSON](data-portability.md#settings-json) already preserves
per-user profiles, vocabulary, sources, rules and budgets for empty-account
restoration. It does not provide a file-managed setup workflow. Transaction data
belongs in private exports, not configuration Git history.

## Acceptance examples

These scenarios define the implemented behavior. Automated evidence and remaining
verification limits are listed below; all fixtures are wholly synthetic.

| Scenario | Expected result |
| --- | --- |
| Map `Booking date`, `Value`, and `Reference` | They become date, signed amount, and readable Description in the existing overview |
| Map the CSV's `Name` or `Counterparty` column to Description | Its nonempty value is a sufficient description for income or expense; no separate reason is required |
| Manually enter `Lunch with Sam` | Save with date and amount without requiring a separate counterparty |
| The file has no column named `Description` | Another suitable text column can supply Description |
| Map Counterparty, then Booking detail | `Example Shop` and `Order 123` appear as `Example Shop — Order 123`, even when the file lists the headers in the opposite order |
| One or more mapped cells are blank | Skip blanks and join the remaining values. If all are blank, supply a description in review or leave the row out |
| Add or change a description during review | The new entry gets that description at commit; repeat import still uses original evidence |
| Map Date, then Amount, then Description | Date and Amount advance to the next field. Description stays active so additional headers can be selected in order |
| Cancel description editing or the whole import | Draft text changes do not write any ledger entry |
| Change a mapping after editing descriptions | Warn before clearing drafts/selections; rebuild preview after confirmation |
| Use a saved compatible profile | Go straight to review without repeating column setup |
| Reuse a profile on a file with reordered headers | Header mappings still resolve without manual remapping |
| A required mapped header is missing | Ask the user to correct the mapping; never substitute another column silently |
| Confirm the profile layout | Open the import overview without creating any transactions |
| Reimport into the same source with another profile | Existing duplicate/provenance checks still apply |
| Edit a saved profile after an earlier import | Earlier transactions and their original import evidence stay intact |
| Create/edit a profile in Imports without a file | Save its owned layout without writing entries, evidence or history; editing preserves the profile ID |
| Cancel the profile editor | Saved profile stays unchanged |
| Resolve a draft-to-match confirmation | Import stays disabled until the user keeps the draft or confirms discarding it; the existing entry is never overwritten |
| Another user requests a profile by ID | No access or mutation is allowed |

## Other deferred work and remaining design choices

- Separate debit/credit columns, unsigned amounts plus a direction column,
  and other transformations.
- Additional date/number conventions, encodings and delimiter detection remain deferred;
  the implemented presets do not imply arbitrary bank-export support.
- Structured counterparty metadata, profiles without any description-column
  mapping remain deferred.
- Transfer/refund semantics remain a separate prerequisite for safely supporting
  exports containing those movements; mapping alone does not classify them.

## Persistence and API

The schema stores owned profile IDs, names, layouts and monotonically increasing
revisions. Names are trimmed, 1–80 characters. Updating requires the current
revision and preserves identity. No sample values belong to a profile. Each new
batch and evidence row stores an immutable JSON layout snapshot; older evidence
has a null snapshot identifying the legacy example parser. Raw uploads are not stored.

All endpoints require authentication; writes, including sample/preview requests,
require CSRF and Origin validation through the existing middleware.

| Endpoint | Contract |
| --- | --- |
| `GET /api/imports/profiles` | Owned `{ id, name, revision, layout }[]` |
| `POST /api/imports/profiles` | `{ name, layout }`, returns the created profile (201) |
| `PUT /api/imports/profiles/{id}` | `{ name, layout, revision }`, returns the updated profile |
| `DELETE /api/imports/profiles/{id}` | `{ revision }`, removes the owned profile (204) |
| `POST /api/imports/sample` | `{ csv, delimiter }`, returns `{ headers, sample, total }`; first five original records |
| `POST /api/imports/preview` | Existing import request plus `profile_id` and `profile_revision`; a draft `layout` instead is allowed only for mapping preview |
| `POST /api/imports/commit` | Existing import request plus saved `profile_id`, `profile_revision`, optional `descriptions` keyed by record number |

A layout contains header names `date`, `amount`, `description`, optional
`description_extra` (an ordered array of headers after `description`), nullable
`external_id`, and explicit `delimiter`, `date_format`, `decimal`, `grouping`.
Existing single-column layouts remain valid with `description_extra` omitted.
All mapped headers must be distinct. Missing or ambiguous mapped headers reject
preview and commit. Sample requests share CSV bounds and structural validation
with mapped parsing. The CSV endpoints accept up to 2 MiB of JSON and profile
operations accept up to 128 KiB.

Both preview and commit reparse the upload. At commit, profile revision checking
and duplicate revalidation run under the same SQLite write lock. Stale revisions
require another preview. Preview has separate `description_error` and structural/value `error`:
blank or overlong text can be corrected without changing original matching evidence.
A description override is trimmed and validated (1–200 characters), may name only
a selected record, and applies only to a new addition. Matches/known rows retain
existing entries. Invalid selected rows or descriptions roll back the entire commit,
including batch history and evidence.

## Verification

`backend/src/imports/parse.rs` tests reordered, missing, and ambiguous headers,
ordered description composition, blank values, explicit date presets, grouped
exact cents, and invalid precision, signs, or overflow.
`backend/tests/ledger/profiles.rs` adds temporary-database profile ownership/CSRF, revision,
immutable evidence, atomic description validation, original-field matching, and
cross-profile/repeated-file regressions. Existing import/history/concurrency tests
continue covering shared guarantees. `frontend/tests/import-selection.test.ts`
covers description eligibility with exact selection totals.

The desktop/phone Playwright journeys include profile creation/editing without a
file, Cancel/Escape, stable IDs/revisions, picker reuse, unchanged history, and
light/dark editor screenshots. They also include keyboard header mapping, semicolon
and explicit parsing presets, ordered Description selection, repair of missing
description headers, description Save/Cancel/Escape, draft-discard warning,
saved-profile reuse, repeat import after edits, and light/dark synthetic screenshots.
