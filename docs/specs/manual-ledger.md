# Manual ledger

Status: implemented; current verification limits are in the
[development guide](../development.md#verification-status).
Manual tracking is independent of accounts and balances. Sources are optional metadata.
Purpose: record personal finances accurately while making incomplete history
visible. [Product scope](../product.md) owns the general recorded-figure semantics.

## Identity

Users are created locally with `create-user`; there is no public signup. Usernames
are normalized to lowercase ASCII letters/numbers plus dot, underscore, or hyphen,
1–80 characters. Passwords contain 12–128 characters and are Argon2id-hashed.

The local operator can use [reset-password](../deployment.md#local-password-reset).
It applies the same password policy and atomically changes the password hash
and account session version. Previously issued sessions fail authentication on
their next protected request. Login uses the version read with the verified hash.
The session endpoint clears a revoked session and returns a fresh anonymous
CSRF token. Other users and the account's data are unaffected.

Sessions are stored in SQLite and use an opaque HttpOnly, SameSite=Strict cookie,
with seven-day inactivity expiry. Login rotates the session ID and CSRF token;
logout invalidates the session. Unauthorized feature reads return the interface to
login, including after logout in another tab; logging in refreshes the CSRF token. Failed login uses a generic credential error.

The browser sends the login's in-memory token in `X-Coinz-Session` with private
requests, including all three downloads. A different cookie session or revoked
login returns 401 before private data is read. Returning to a tab checks the
session again. A mismatch closes private dialogs, clears drafts and returns to
login even when both accounts use EUR. Initial session discovery and login
do not require an existing identity. Write CSRF and origin checks still apply.
HTTPS deployments enable the Secure cookie flag.

Private reads and writes require a valid user. Source or transaction IDs owned
by someone else produce the same not-found result as nonexistent IDs. List and
summary responses never include another user's data. Cookie-authenticated writes,
including login/logout, require the CSRF token obtained from the session endpoint.
An Origin header, if supplied, must match the configured browser origin.

## Local account administration

The [operator commands](../deployment.md#local-account-administration) are
CLI-only. Listing returns usernames without credentials or financial details.
Reset and deletion show the target, scope, counts and backup reminder before
requiring an exact username. Missing, mismatched or stale confirmation leaves
the account unchanged. Both operations revoke all sessions for that login and
atomically remove its entries, links, classifications, rules, sources, import
history and evidence, plans, receipt associations and setup progress. Other
accounts and browser-local preferences are unaffected.

Reset retains the username and password. Signing in starts onboarding again.
A previously imported file is eligible for a fresh import. Deletion also
removes the login. Recreating the same username never restores old sessions.
[Account tests](../../backend/tests/ledger/accounts.rs) cover both operations,
including an intervening edit and rollback on a failed final delete.

## Optional sources and exact amounts

A source has an owned ID, a trimmed name of 1–80 characters, and a latest entry date
when known. It identifies provenance such as cash, a card, or a distinct bank export
stream. Creating a source requires no balance. Source names are not unique and are
not identity keys for deduplication. Source editing/deletion is not implemented.

A transaction may omit `source_id` or explicitly set it to null. Both mean no source;
the UI calls the source No source. Entry method is shown separately. The default manual form uses no source. Source metadata may be attached, replaced, or cleared
while editing. All provided IDs must belong to the authenticated user. Source/entry writes reject
unknown fields, including the retired `account_id`, rather than silently discarding
provenance from an outdated client.

Monetary inputs are strings such as `12`, `12.3`, `12.34`, or `12,34`, with no grouping,
exponent, or currency symbol. Ignore surrounding whitespace; reject precision
beyond two decimal places instead of rounding. Transaction inputs are strictly
positive, with `income` or `expense` determining the stored sign. Stored amounts
are i64 cents. Return cents as decimal strings and display them exactly with BigInt.
Derived period totals outside the supported i64 range produce a validation error.

## Regional preferences and currency

Implemented in v0.2.0. Each login owns one currency, EUR (default), USD, GBP
or CHF. All have two decimal places. Choose it on the first setup screen or
in Settings → Regional preferences. Changing it in Settings confirms a reload
that discards unsaved drafts. The first saved entry, budget month or import
batch locks the currency, including after deletion or backup replacement.
Classifications, sources and profiles alone leave it editable. Only an operator
account reset clears this lock and returns the account to EUR. No conversion.

Login and session responses include `user.currency` and `user.currency_locked`.
`PUT /api/currency` accepts e.g. `{"currency":"USD"}` with normal CSRF protection.
The UI sends `X-Coinz-Currency` with data requests. An absent unit on entry,
budget or import writes means EUR for legacy clients. A stale unit or a locked
change returns 409. [File checks](data-portability.md#currency-compatibility)
apply independently.

Date and number preferences belong to this browser across logins. Dates default
to `DD.MM.YYYY`. Other orders are `DD/MM/YYYY`, `MM/DD/YYYY` and `YYYY-MM-DD`.
Type the displayed format or eight digits in that order. Up and Down step one
day. A calendar button offers native selection. Invalid dates block submission.
For example, `29022024` in the default format saves `2024-02-29` and carries
forward on Save and add another. The same day in 2025 is invalid. Calendar
dates never pass through a time zone.

Numbers default to `1,234.56` with `1.234,56` also available. A USD expense of
123456 cents can display as −$1.234,56 and opens for editing as `1234,56`.
Both decimal separators remain valid for ungrouped amounts. Bank import
profiles and portable files keep their own parsing rules.

## Categories and labels

The [classification spec](classification.md) owns the single category bucket,
optional labels, management, setup, manual form, bulk assignment and filters.
Classification is independent of sources and income/expense. The optional source
controls in the manual form are secondary and collapsed initially.

## Entries and reporting

An entry has an optional owned source, strict calendar date (`YYYY-MM-DD`, years 0001–9999),
trimmed description (1–200 characters), and nonzero signed amount. Creation, editing
(including changing or clearing source), and deletion update the ledger atomically. No date
constraint depends on source creation. Future-dated entries are currently ordinary
recorded transactions in their respective month; planned entries are deferred.

Identical legitimate purchases are allowed. The UI prevents repeated submission
while saving. A new manual save uses a fresh UUID `Idempotency-Key`. If the
response is lost, check the ledger before starting another entry. The open
editor locks the uncertain draft and can retry the same submission, including
Save and add another. A matching live entry returns its ID with 200. Changed
details with the same key return 409. A confirmed save resets the key, so two
intentional identical purchases both count. Keys are per owner and live entry.
Closing the editor loses the retry key. Deletion or account replacement ends
the guarantee. API clients omitting the key create a new entry on each POST.

The [Dashboard and Entries spec](reporting.md) owns screen navigation, period
filters, pagination, and reported totals. Ordinary credits are income and debits are spending. Apply the exceptions below
before calculating net as income minus spending.
No balance observation affects these totals. The legacy `/transactions` and
`/summary` API reads retain monthly/source filtering, defaulting to the server's
UTC month when omitted. New screens send explicit date/month bounds.

## Transfers and refunds

Implemented. Existing entries retain their original meaning. Use Add or Edit
to mark **Internal transfer** for either direction. For a received amount,
choose Income, then **Link as a refund** and find a purchase by description.
Edit a refund to unlink it. This restores its ordinary income treatment and
previous category. Labels and source remain independent.

- Each refund is positive and links to one owned, non-transfer expense dated
  on or before the refund. Multiple partial refunds are allowed up to the
  original amount in total. The current purchase category applies, including
  subsequent changes or Uncategorized. Edit the purchase to change it.
- Unlink before deleting either entry (including bulk or batch removal), marking
  a linked leg as a transfer or making an edit that would invalidate the link.
  Release expected-income links in Budget before changing treatment. Marking or
  linking advances edit revisions for batch protection. Import matching still
  uses the original evidence. Reimporting never resets treatment.
- POST accepts optional `is_transfer` and `purchase_id`. PATCH fields `transfer`
  and `refund` take a boolean and a purchase ID (null to unlink) respectively.
  The ledger returns both fields. Search eligible expenses with
  `entry_type=purchase` and an inclusive end date. Commit revalidates ownership,
  dates, roles and totals under the write lock. See [integration tests](../../backend/tests/ledger/treatments.rs).

- An internal transfer stays in the ledger. Exclude each marked leg from income,
  spending, net and budget actuals, even when only one side was imported.
- A linked refund reduces spending in the original purchase category on the
  refund date. It does not count as income or satisfy an expected-income item.
  Apply the usual report dates and budget cutoff to the refund itself.
- For a €100 January clothing purchase refunded in full in February, January
  clothing spending stays €100. With no other entries, February clothing
  spending is −€100, income is €0 and net is +€100. Across both months the
  purchase and refund cancel out.
- Automatic matching is deferred. Never infer either treatment from a description
  or silently reinterpret historical entries.

## Direct editing, selection, and provenance

Compact rows show the description, date, source, and amount. The pencil sits next to the amount on desktop and beside the classification controls on narrow phones. It opens the same dialog used to add a transaction, with the current
values filled in. Both modes show amount and kind, description, date, category,
labels, and an optional source disclosure. Add starts with a blank expense and
can offer rule suggestions. Assigned archived categories and labels remain
available when editing. Category and label shortcuts remain on each row.

The category and label pickers support creation through search. New source opens
a short name form inside the source disclosure. Creating any of these items
makes it available immediately and selects it in the draft. Discarding the draft
leaves the new item available for future transactions.

On Overview (Month) and Ledger, **+** opens Add transaction, including
Shift-produced plus and keypad plus. Shift+F2 remains an alias. Ignore zoom,
repeats,
composition, editable controls, open dialogs, the user menu and the import workspace.
Focus starts on Amount. Tab moves to Description, kind, calendar date, optional
suggestions, classification and source. Enter in a text field saves the entry.
Save closes and returns keyboard focus to Add transaction. Edit announces the entry
and selects Amount. Ctrl/Cmd+Enter in either editor requests the normal
validated save once. Escape dismisses an inner picker before the editor’s
dirty-draft safeguards apply. Add and Save show platform keyboard hints.

**Save and add another** announces a confirmed save, keeps the selected date as
the new clean baseline and focuses Amount. Reset to a blank expense with no
source, category, labels or previous suggestions. For example, record a €12.34
Food purchase labeled Trip from Wallet, then a €5 tea on the same day. Only
the first has those assignments. Both appear exactly once. A failed refresh
after success is reported separately and Retry only reads data.
See the [keyboard journey](../../frontend/e2e/keyboard.spec.ts).

Save or Save changes applies the draft as one atomic write.
Validation errors leave the draft open. Close or Escape closes a clean dialog.
A changed draft asks whether to keep editing or discard before closing. Only
one draft can be open at a time. After editing, focus returns to the pencil, or
to the workspace heading if the entry left the filtered results.

The editor submits only changed fields and category, plus label additions and
removals. Unrelated concurrent changes are preserved. Concurrent changes to the
same field use last-write-wins; optimistic conflict detection is deferred.

Entry selection uses a round native checkbox in the left gutter. Selected entries
highlight the whole row and show a minus inside the round control, indicating
that it can be deselected. Clicking the row background or noninteractive metadata
toggles selection. The pencil and classification controls have their own actions. Selecting text does not select
a row. Disabled/saving rows ignore background selection. Native checkbox focus
and Space provide the keyboard equivalent; row containers do not add tab stops.
Opening and canceling the editor keeps the selection. Entries use separated row
surfaces without horizontal separators. The dashboard's unshaded latest-entry
preview retains its horizontal lines.

The background alone flips in over 280 ms on selection and fades out over 160 ms
on deselection. Text, controls, row height, and spacing remain stationary. Quick
changes cancel old animations from their current visual state. Initial rendering
does not animate. Reduced-motion preference disables effects immediately,
including when enabled mid-animation. Select-all and Clear selection use the same
row feedback. The selection scope and deletion semantics below are unchanged.

On fine pointers row selection controls reveal on hover or keyboard focus. Reserve
their space to avoid shifting content. Once any row is selected, show all controls.
Touch devices keep controls visible. The separate Settings sidebar contains Always show selection
controls, defaults off and stores only a boolean in localStorage; storage failure
keeps the default/session view usable. It does not enable editing or contain finance
or authentication data.

Selection is scoped to displayed entries and cleared when filters change or the list
reloads. Select up to 100 at a time; the select-all label states first 100 when needed.
The selection line shows the count, Clear, direct actions for setting a category,
adding labels, or removing labels, and a bin. The classification actions
open a dialog showing the selection count and require an explicit choice before
applying. Remove labels shows only labels present on the selection. Cancel keeps
the selection, and applying changes clears it. Selecting one entry also offers
[Create rule from this entry](labeling-rules.md#suggestion-semantics).
The bin opens one confirmation for the selected entries. It shows the count,
page scope, and reimport consequences without moving the toolbar or the rows.
The confirmation appears as a compact dialog on desktop and a bottom sheet on
phones. Focus starts on Cancel. Cancel or Escape returns focus to the bin and
keeps the selection. After deletion, focus returns to Select displayed entries
or to the workspace heading if the list is empty.

Ledger and report entries include `revision`. PUT, PATCH, DELETE, bulk deletion
and classification writes require `X-Coinz-Revisions`, a JSON object mapping
each affected entry ID to its displayed revision. Under the write lock a stale
or missing revision rejects the whole operation with 409. A failed edit keeps
its draft for comparison. Copy changes before reloading. For example, after a
€20 expense becomes €25, an old €22 edit and an old selection containing that
entry both fail. Receipt linking also invalidates a pending deletion.

Bulk deletion validates all IDs and ownership under one write lock and deletes
atomically. A missing/foreign ID rejects the entire set; reject empty, duplicate,
or more-than-100 ID lists. Delete associated import evidence so these entries
can be imported again. No undo is promised. CSRF applies to bulk deletion and
inline writes.

`origin` is `manual`, `csv`, or `unknown`, independent of the editable source.
New manual/API entries have manual origin; new import additions have csv origin.
Matching adds evidence without changing origin. Unknown origin remains supported
for portable entries; source metadata never determines origin.
List responses include `csv_linked`; non-CSV-origin entries with evidence say CSV
matched. The entry list no longer renders an import-details foldout. The owned provenance
API remains available (up to 20 rows) for future interfaces and regression tests,
showing original source, record number, date, description, and amount. Filenames
are stored only for new [import-history batches](import-history.md), never inferred
for older evidence.

## API

All routes use `/api` and snake_case JSON. Input monetary amounts are strings; output
`*_cents` fields are decimal integer strings. CSRF-protected writes use the token
from `/session`.

| Method and route | Purpose |
| --- | --- |
| `GET /health` | Public process health |
| `GET /session` | User or null, plus CSRF token |
| `POST /login` | Username/password; returns user and rotated CSRF token |
| `POST /logout` | Invalidate session |
| `GET /sources` | Owned source names/IDs and latest entry date; no balance |
| `POST /sources` | Create provenance metadata using `name` |
| `GET /transactions?month=…&source_id=…` | Filtered owned entries |
| `POST /transactions` | `source_id`, `date`, `description`, `amount`, `kind` |
| `PUT /transactions/{id}` | Replace editable fields with the same request shape |
| `PATCH /transactions/{id}` | Apply an editor delta atomically or change one field |
| `POST /transactions/bulk-delete` | Atomically delete 1–100 distinct owned `ids` |
| `GET /transactions/{id}/provenance` | Up to 20 owned original CSV evidence rows |
| `DELETE /transactions/{id}` | Delete an owned entry |
| `GET /summary?month=…&source_id=…` | Income, spending, net, count, month |

A single-field PATCH uses `field` (`description`, `date`, `source`, or `amount`)
and `value`. Amount also requires `kind`. A grouped edit accepts a `changes` list
of those field edits, an optional `category: { id }` (null ID clears it), and
`add_label_ids` and `remove_label_ids` lists. Omitted parts keep their current values.

Success is 200 for reads/login, 201 for source/entry creation, and 204 for
entry updates, logout, and deletions (including bulk deletion). Domain errors use
`{"error":"message"}`: 401 authentication, 403 CSRF/origin, 404 missing/inaccessible
records, and 422 validation. Origin errors name the configured app address;
token errors ask for a refresh. Framework JSON/body-size rejections can have another
shape, which the UI handles generically.

## Schema baseline

The definitive v0.2.0 `0001_initial.sql` creates the ledger directly with
optional sources, onboarding, session versions, currency locks, transfers and
linked refunds. It omits retired account, opening-balance and snapshot tables.
Server and CLI must reject incompatible histories without rewriting data or
adopting an untracked schema. A prior six-migration database must fail even
though it has equivalent application tables. Reopening a compatible database
preserves entries and ownership. See [schema tests](../../backend/tests/schema.rs)
and the [operator transition](../deployment.md#upgrades-that-require-a-clean-database).

## Acceptance evidence

- Income €2,000 and expense €12.34 in November yield November spending €12.34
  and net €1,987.66, without any opening figure. Older history is accepted.
- Changing/deleting the expense updates totals; December entries stay out of
  November. Source responses contain no inferred balance/opening fields.
- Another user cannot access/mutate entries or sources through guessed IDs.
- Invalid precision/date/sign requests leave records unchanged.
- Manual entries appear in all-source totals despite having no source. Selecting
  a source includes only its entries; attaching/clearing provenance changes only
  that filter's membership, not the all-source totals.
- Former Accounts/snapshot routes return 404; no balance CRUD is exposed.
- Grouped edits roll back if any field or classification is invalid. Field-specific
  updates preserve the other entry fields and origin; CSV matches
  retain the existing entry and expose its original import evidence.
- A bulk deletion containing a missing or foreign ID rolls back the entire set.
  Successful deletion releases linked imports for reimport.

`backend/tests/ledger/entries.rs` covers entry writes and ownership.
`backend/tests/ledger/auth.rs` covers session rotation, persistence, logout, and CSRF/origin. The expiry policy uses the session
library and has not been tested with a simulated clock. `frontend/tests/money.test.ts`
covers exact display/edit values; `frontend/tests/appearance-period.test.ts` covers
appearance preference validation and bounded month navigation.
`frontend/tests/selection-highlight.test.ts` covers flip/fade separation, interrupted
motion, stale completion callbacks, reduced motion, and action cleanup. The desktop/phone
journeys in `frontend/e2e/ledger.spec.ts` cover grouped editing, draft discard, selection preferences,
deletion confirmation, round row selection, editor focus restoration, keyboard
selection, reduced motion, appearance, dashboard navigation, and period filters
alongside manual entry.

## Appearance and user menu

The account button opens an anchored popover containing **Settings** and **Log
out**. It opens above the expanded sidebar footer, beside the collapsed rail, or
above the account button in More on phones. Escape returns focus to the trigger
and outside presses dismiss the popover.

**Settings** is available at `/settings` and directly in More. It contains
appearance, selection visibility, regional preferences, account and
[data portability controls](data-portability.md). Back from an in-app visit
restores the previous workspace, including Ledger filters or the Budget
month and draft, and focuses the workspace. A direct load or reload offers
**Back to Overview**. In-flight restore operations block navigation. Account
replacement still requires an explicit confirmation and clears the previous
account data and draft.

Appearance offers System (default), Light, and Dark. A validated localStorage
preference (`coinz.appearance`) contains only that enum; missing/invalid/unavailable
storage means System. Apply the saved choice before initial paint. CSS `color-scheme`
and `light-dark()` tokens follow OS changes immediately in System mode, including
native inputs and dialogs. Overrides remain independent of OS changes and persist
across reloads when storage is available. No financial or authentication data is
stored with the preference. Backend figures and APIs are unaffected.

The color palette is an independent browser preference. The
[account setup walkthrough](onboarding.md#appearance) starts with the same picker
used in Settings. It previews Sage / Chalk, Slate / Mist, Lavender / Graphite,
Sand / Olive, and Clay / Mushroom. Settings changes the palette immediately.

The browser stores the palette ID in `coinz.palette` and applies it before first
paint on reload. Changing the palette preserves the System, Light, or Dark
choice. For example, Clay / Mushroom in System mode follows device changes,
and switching to Lavender / Graphite under a Dark override keeps it dark.
A browser with a missing or invalid preference starts with Sage / Chalk and
can use the account's saved onboarding choice after sign-in. If storage is
unreadable, Settings can apply a choice for the current page session.
The desktop and phone journeys in `frontend/e2e/palette.spec.ts` exercise these
paths. The [design guide](../design.md#evolution) links to the color and mark references.

## Bulk transfer correction

Select up to 100 displayed entries. Mark as internal transfer or Remove transfer
status previews eligible, unchanged and protected counts and the changes to gross
income, spending and net across dates. Both sides stay separate. Linked refunds,
their purchases and expected-income receipts are protected. Confirm only after
review. To reverse, select affected entries under All and choose the other action.

POST /api/transactions/transfer-preview takes ids and is_transfer plus the
existing revision header. POST /api/transactions/transfer also requires the review
token. The server repeats ownership, revision and link checks under the write lock.
A stale selection requires fresh review. Only transfer status changes. Existing
edit tracking protects the batch and bank evidence still identifies repeat imports.
