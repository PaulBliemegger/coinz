# Monthly budgets

Status: implemented. See [verification status](../development.md#verification-status) for executed checks.

## Plan and recorded figures

`/budgets` provides independent calendar-month plans. A month contains a savings
reservation, optional targets for owned categories, and named expected-income
items. No plan is required to record or import entries. A missing category target
means Not set; an explicit zero means a zero spending target. There is no rollover,
automatic allocation, recurring commitment engine or account balance tracking.

The visible Recorded through date defaults to the browser's local calendar date.
Budget actuals include only owned entries within the selected month on/before that
date. Future-dated entries do not count early. This differs intentionally from
Overview and Trends, which show all records dated within its selected periods.

The backend calculates exact integer cents:

- From recorded income = recorded income − all recorded expenses − reserved savings.
- Including pending income = recorded income + pending expected income − all recorded
  expenses − reserved savings.
- Left to allocate = named planned income − category targets − savings reservation.
- Category remaining = its target − its recorded expenses; Not set has no remaining
  target. Negative amounts mean the limit is exceeded, not that an entry is rejected.

Unbudgeted and Uncategorized expenses still reduce both overall spending-room
figures and are shown separately. Income is never silently netted against a
category's expenses. Labels do not multiply actuals. Savings is a planned
reservation, not a recorded expense or proof of money saved. The [transfer and refund rules](manual-ledger.md#transfers-and-refunds)
apply to budget actuals at the same cutoff. Neither transfers nor refunds are eligible receipts. These monthly calculations
are not bank balances or assurances of available cash.

## Expected income and matching

Each item has a name, planned amount, optional recorded-income links, and a
Nothing more expected flag. Linked entries must be owned positive income from the
same calendar month. Each entry can fulfill only one expected item across plans.
Received totals include eligible links through Recorded through. Pending equals
max(planned − received, 0), or zero when Nothing more expected is checked. This
supports partial payments, larger receipts, cancellation and final lower payments.
All recorded income is counted once in overall figures whether matched or not;
matching only reduces the still-expected amount. It creates no transactions.

Receipt ownership/date/sign are checked again on save. Later ledger edits can
make a link ineligible; the report flags it, excludes it from received income,
and lets the user remove unavailable links. A moved receipt must be unlinked from
its former plan before matching in a different month. Deleting an entry removes
its link, without deleting the plan; pending reopens unless explicitly completed.
An explicit completion flag continues to mean nothing further is expected.
Category expense drill-down links use the same recorded-through cutoff; months
wholly beyond that cutoff have no recorded-expense link.

## Editing, copying and category lifecycle

A saved allocation summary precedes the editors, including for an empty month.
The editors follow in this order: Expected income,
Set aside for savings, then category targets and their recorded comparisons.
Edit income activates income names, amounts, completion flags and receipt links.
Add income also opens the first row directly and focuses its name. Savings and targets open independently. All sections
contribute to one monthly draft and share Save plan and Cancel. Activating another
section preserves edits already made in the first. Returning to a retained draft
opens all three editors.

The summary above the editors shows expected income minus category targets minus the savings
reservation as Left to allocate. A negative result reads More allocated than
expected income. These figures describe saved planning assumptions. The recorded comparison below the editors
shows income After recorded spending and savings, and Including income still
expected, with the recorded-through date and component amounts visible. These
figures use the existing spending-room calculations. Category rows retain the
saved target differences while a draft is dirty. Overview and Trends own the
main reports.

Changes stay local until Save plan. Save returns to the saved view. Cancel restores
the saved plan, asking before discarding changes. One unsaved month is retained
in memory while navigating within the same tab, so visiting Overview or Entries
and returning resumes that month's draft with Save and Cancel available. Returning
through another month's link resumes the existing draft and names its month.
Switching months, changing Recorded through, or copying with a dirty draft offers
Keep editing or Discard changes. Copy uses the shared calendar-month picker and
names both the source and destination.

Restoring Settings while Budget is open reloads the displayed month and
recorded-through date. With no draft, the restored plan appears immediately.
An unsaved draft stays open with a notice if the saved revision changed.
Cancel and confirm discard to see the restored values.

Drafts keep their original save revision when recorded figures refresh, so another
writer's changes still cause the ordinary stale-save error. Logout, session expiry,
a different user, and reloading or closing the tab clear the in-memory draft.
Reloading or closing with an open dirty editor invokes the browser's leave warning.
A failed save keeps the draft available for correction. Loading and read errors
hide old figures, expiry returns to login, and a successful save is reported
separately from a failed reload.

Expected-income items show linked receipts by description, date and amount when
visible through the cutoff. The user can unlink them directly or open the picker
to choose recorded income. Received and still-expected amounts come from the
saved plan, with that scope visible when a draft is dirty. A receipt outside the
cutoff may still be eligible in the month. When a linked entry changes and
becomes ineligible, the editor flags it and offers unlinking.

Concurrent saves use an owned month revision checked under the write lock; stale
writers must reload. Validation failures roll back all changes. No entry amounts,
classifications or import provenance are changed by budgeting. Adding, changing
or removing receipt links advances the linked entries' edit revisions for import
removal protection; unchanged links and other plan edits do not.

Copy plan copies amounts, names and category targets into the destination draft.
It clears expected-item identities, receipt links and completion flags, skips
archived categories with an explicit notice, and requires Save to persist. Saving
one month never modifies another. Archived targets remain editable in their
existing months but cannot be added to a new month until restored. Physical
category deletion previews the affected monthly target count, removes those
specific targets and advances affected plan revisions; archival preserves them.
Deletion review fingerprints include target amounts and plan revisions.

For example, a saved €2,400 Salary item linked to a €1,000 receipt shows €1,000
received and €1,400 still expected. Changing the amount or unlinking the receipt
marks the plan as unsaved. Cancel restores both the amount and link. Copying that
month to a new draft carries the €2,400 assumption without the receipt.

## API and evidence

- `GET /api/budgets/{YYYY-MM}?as_of=YYYY-MM-DD` returns a saved plan or an empty
  revision-0 draft, category targets/actuals/year comparison, expected-income
  items and eligible receipt choices, and backend-calculated spending-room sums.
  The month comparison returns spending in targeted categories, the difference
  from their targets, and recorded income minus planned income.
- `PUT /api/budgets/{YYYY-MM}` accepts `revision`, `savings` (account-currency input string),
  `categories: [{category_id, amount}]`, and `income: [{id, name, amount, complete,
  transaction_ids}]`. New expected items use null/omitted IDs. Existing IDs must
  belong to this user and month. Amounts are exact nonnegative amounts with at most
  two decimals; reads return integer-cent strings. At most 500 category targets,
  100 income items and 500 links per item are accepted. The monthly plan route
  accepts up to 4 MiB of JSON, including receipt IDs.
- Derived differences use exact i128 cents strings; persisted amounts and each
  independently summed amount use checked i64 cents. Ownership and category kind
  also have composite foreign keys. Cookie writes require CSRF/Origin validation.

Integration cases in `backend/tests/ledger/budgets.rs` cover unset/zero, savings, partial
and completed receipts, unbudgeted spending, cutoff dates, year comparisons,
foreign targets/receipts, duplicate matching, rollback, stale saves and deletion
reviews, archive behavior and edited receipt lifecycle. The desktop/phone journey
in `frontend/e2e/budgets.spec.ts` covers saving and cancelling a draft, keeping or
discarding changes on month switches and copy, partial receipt matching, correction
after a linked receipt moves, and light and dark screenshots.

Settings restoration can temporarily leave receipt links waiting for their CSV
entries. The [portability contract](data-portability.md#settings-json) defines the
warning, edit guard and reconnection behavior for that state.

## Deferred

Automatic rollover, envelope funding, annual saving-up targets, label budgets,
recurring expense commitments, scenario forecasts and balance calculators remain
future work. Budgets use manually entered assumptions; historical averages do not
automatically become targets.
