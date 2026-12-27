# Local labeling rules

Status: implemented. Browser/visual verification limits are recorded in the
[development guide](../development.md#verification-status). This feature uses local,
deterministic description matching; no AI, external service, merchant database,
or silent learning is involved. [Classification](classification.md) owns category
and label meaning, assignment, archival, and deletion.

## Rule definition and management

Organise can filter saved rules by name, condition or target, including labels.
Clear search restores the full list and filtering preserves the current editor.


Organise → Rules lists owned rules with conditions, category, label and transfer actions,
active/paused state, and editing controls. New/Edit opens an inline form. A rule
has a name (1–60 trimmed characters), a Rule status, one description condition,
optional source restriction, and at least one action. Source is shown with the
match fields when sources exist and defaults to all sources and source-free
manual entries. It is independent of CSV parsing profiles.

Conditions: equals, contains, or contains word, with 1–200 trimmed characters.
Matching uses Unicode lowercase conversion. Contains is a literal substring, not
regex/SQL wildcard syntax. Equals matches the whole description. Contains word
requires one alphanumeric word; punctuation and non-alphanumeric characters mark
word boundaries. It matches “COFFEE-shop” but not “coffeeshop”. Unicode canonical
equivalence and locale-specific case folding are not promised.

Actions can suggest an internal transfer alone or alongside a category and up to 100 distinct labels. The rule form uses searchable category and label pickers. Create an item
from search to add it to the shared catalog and select it in the rule draft.
Canceling the rule leaves the new item available. Active rules must target
active owned items. Paused rules may retain archived targets for editing.
Choosing no actions is invalid. Edits require the
current rule revision, preventing stale saves. Rules can be deleted with explicit
confirmation; existing entry classifications are preserved.

Preview matching entries evaluates the draft against owned recorded descriptions
and optional source scope. It reports the exact match count and up to ten examples,
with dates and exact amounts. A draft from history suggestions also shows its
uncategorized match count and examples. Changing the draft hides stale preview results.
Saving a rule changes future suggestions only; it does not rewrite history.

## Suggestion semantics

Evaluate all enabled matching rules. Distinct suggested labels combine; identical
category proposals agree. Different nonempty category proposals produce a conflict,
with candidate IDs and matching rule names rather than an arbitrary winner. Rules
that only add labels do not introduce category conflicts. Empty category actions
mean “leave unchanged”, never “clear”. A source-restricted rule applies only when
the entry has that exact owned source.

Manual entry requests suggestions as description/source changes and ignores
superseded responses. A disclosure explains matching rules. Use suggestions for
untouched fields explicitly accepts proposals; manually chosen category (including
Uncategorized) and label sets remain unchanged. Conflicting categories are not
automatically selected. Users can still record an entry manually or without labels
if suggestion reads fail. General entry-creation API calls do not run rules silently.

After successful manual entry, a contextual Create rule action opens a prefilled
rule draft. In Entries, select one transaction and choose Create rule from this
entry under Actions. The draft uses the exact description with Equals and the
chosen category/labels. A Ledger transfer also seeds the transfer action.
The user can broaden it, preview, save, or cancel. Entry-origin drafts use a dialog;
Organise uses the inline editor. Neither path silently learns or saves a rule.

### Rule drafts from imports

After classifying a suggested group during review, the import receipt can offer
a **Contains** draft for the shared phrase and chosen category. Commit checks the
literal using the rule matcher against all newly added entries. At least two
different descriptions must still have the explicit group assignment, and every
matching addition must have the same category. Changing a row's category clears
its group assignment. The Contains draft sets the category and preserves labels.

The receipt also offers **Equals** drafts when two or more additions have the
same whole description, category, and label set. An Uncategorized group can
suggest labels. Groups without actions, groups with mixed classifications, and
Equals drafts fully covered by a Contains draft are omitted. Known, matched,
skipped, unselected, and native Coinz restore rows do not contribute.

Drafts default to the selected import source. A source-free import defaults to
all sources and manual entries. The receipt shows the scope, actions, and the
count and up to three examples of supporting entries. Existing active rules
suppress a draft if they already suggest all of its actions for the group or if
its category action would conflict on a matching addition.

**Edit draft** opens the rule editor with the proposed fields filled in. The
user can change the fields, preview matches across recorded entries, and save
the rule. Canceling the editor returns to the draft. Dismissing a draft removes
it from that receipt without changing rules or entries. Saving removes the draft
and adds a rule through the usual save action for future suggestions. Drafts are
temporary and available from the current receipt.

### Rule suggestions from recorded history

**Find rule suggestions** in Organise → Rules scans recorded entries on request.
It checks all sources and source-free manual entries, including earlier imports.
The short list uses repeated whole descriptions and shared literal phrases of
two to four words from different uncategorized descriptions. Single generic
terms such as PAYMENT, generic-only phrases, and numeric references within a
phrase do not seed groups. A one-off description needs a shared phrase to count.
Groups already represented by other results are omitted. The scan reports a
loading, empty, or retry state and does not save entries or rules.

Each suggestion shows the proposed condition, scope, uncategorized match count,
and up to three uncategorized examples. When matching categorized entries exist,
it also shows the total match count. Both counts use the editor's rule matcher and
source scope. A category is prefilled when matching categorized entries consistently
use one active category and existing rules do not disagree with it. With missing
or mixed category evidence, the draft leaves the category choice open.

If a single enabled rule covers a group's uncategorized entries and the category
proposals agree, **Preview history** opens the normal review for that rule. Its
preview can include other matches in the rule's own scope. If enabled rules propose
different categories within the group, the suggestion names those rules and does
not pick a category. **Edit draft** opens the normal rule editor. Cancel leaves
rules and entries intact. Saving, previewing historical changes, and confirming
those changes are separate actions.

## Import review and consistency

A matching transfer rule offers a separate unchecked Internal transfer control.
Leaving it off declines the suggestion without changing categories, labels or
duplicate decisions. Accepting excludes that addition from the selected and
recorded gross amounts. Changing the description requires fresh consent.
Commit verifies the rules revision and match against the reviewed description
and source. For manual entries use the existing Internal transfer checkbox.


Preview evaluates rules for eligible new/possible-duplicate rows and returns a
ruleset revision. Suggested classifications seed local drafts for new rows and
explicitly kept purchases. Matching-rule disclosures explain the result. Known or
matched entries preserve their stored classification. Existing draft-to-match
confirmation applies to suggestion drafts too.

**Suggested groups** identifies shared leading phrases of at least two words
among selected uncategorized additions with distinct descriptions. It prefers
longer phrases and shows all selected additions that would match the literal
Contains condition, including matches elsewhere in the description. A group
does not appear if any matching addition already has a category, an explicit
Uncategorized choice, or a category conflict from existing rules. Review the
entries, then choose or create a category to apply it to the group using the
[import classification picker](classification.md#import-review-classification). Selection,
duplicate decisions, and the entries' labels stay as they were. The group edit
is part of import review and offers a rule draft only after commit.

Description edits refresh suggestions independently of original import evidence.
Manually edited category and label sets retain precedence when suggestions refresh.
Unspecified dimensions follow the new proposals. A failed refresh blocks importing
the affected selected row until refreshed/reviewed. Conflicting selected additions
require an explicit category choice; explicitly choosing Uncategorized is valid.
Removing category and label suggestions preserves manual choices and transfer
consent. Leaving a duplicate for later and selecting Keep again preserves the
unchanged draft. Discarding a draft to match restores the original description
and rule suggestions if the user later returns to Keep.

Commit verifies the preview ruleset revision under the same SQLite write lock as
duplicate validation. Rule creation, edits, enable/pause, deletion, and affected
target archive/delete invalidate stale previews. The user must review again;
there are no silent new rule applications. Supplied classification drafts are
authoritative and revalidated. For an addition without a draft, rules can supply
classification only when a rules revision was provided. Conflicts still block.
Legacy API imports omitting the revision retain their explicit/manual behavior.
Known-row retry drafts never overwrite later entry edits.

Initial rule assignments are part of the creating import's revision baseline;
subsequent manual or explicit historical-rule changes are protected edits.

## Applying to existing history

Transfer rules include already marked entries in review. The preview distinguishes
status changes from already correct and protected entries and reports the effect
on income, spending and net. A protected entry is skipped for the entire combined
action. Other matching entries can still receive missing classifications.
Use [Ledger correction](manual-ledger.md#bulk-transfer-correction) to undo a mark.

Preview history is a separate explicit action for an enabled rule. It covers all
owned recorded history in that rule's source scope. Only Uncategorized entries
receive a category; existing categories remain. Missing labels are added without
removing existing labels. This explicit action may re-add a previously removed
label, which is why it requires a reviewed confirmation.

The preview reports the affected-entry count and up to ten examples with proposed
category/label additions. Confirmation names the full affected count, not merely
the example count. A fingerprint covers the ruleset revision, rule revision, and
matching changes/entry revisions. Apply re-evaluates under a write lock; any stale
affected set rejects the operation. All changes commit atomically. This action
never creates/deletes financial entries or changes amounts, dates, or provenance.

## Target lifecycle

Archiving a targeted category or label pauses dependent rules with an explanation.
Restoring a target does not resume them. Deleting a target pauses dependent rules
and removes the deleted action reference; other actions remain for review. A rule
left without actions must be repaired or deleted. The classification deletion
warning includes both affected entry and dependent rule counts. Rule deletion
does not reverse past applications.

## API

All routes are session-owned. All POST/PUT/DELETE requests require CSRF/Origin
protection, including read-only POST previews/suggestions.

- `GET /api/rules`: `{ revision, rules }`, including paused rules. A rule includes
  `id`, `name`, `operator`, `pattern`, nullable `source_id`/`category_id`, `label_ids`,
  `mark_transfer`, `enabled`, `revision`, and nullable `pause_reason`.
  Omitting `mark_transfer` defaults to false.
- `POST /api/rules`: definition fields above except ID/pause reason; returns 201
  with ID. `PUT /api/rules/{id}` requires the current `revision`; returns 204.
- `DELETE /api/rules/{id}` requires `{ revision }`; returns 204.
- `POST /api/rules/preview`: draft definition; returns `match_count`, `examples`,
  `uncategorized_count`, and `uncategorized_examples`.
- `POST /api/rules/suggest`: `{ description, source_id? }`; returns `revision`,
  `matched_rules` with conditions/actions, `category_id`, `category_candidates`,
  `label_ids`, `mark_transfer`, and `conflict`.
- `GET /api/rules/history-suggestions`: up to six suggestions with `operator`,
  `pattern`, `source_id` (null for all), nullable `category_id`, `match_count`,
  `uncategorized_count`, `examples`, nullable `covered_by`, and
  `conflicting_rules`. Rule references contain `id` and `name`.
- `GET /api/rules/{id}/apply-preview`: `affected_entries`, `examples`, and `token`.
  It also returns `transfers` with affected, already correct and blocked counts
  and signed income, spending and net deltas in cents across all dates.
  `POST /api/rules/{id}/apply` requires `{ token }`; returns 204.
- Import preview additionally returns `rules_revision` and per-row
  `rule_suggestions`. Commit accepts optional `rules_revision`. Classification
  drafts use `mark_transfer` for explicitly accepted new additions. They also
  include optional `category_confirmed`/`labels_confirmed` markers; only
  explicit category confirmation resolves a conflicting proposal. A category
  explicitly chosen for a suggested group includes its optional `rule_pattern`
  on each affected classification draft.
- Import commit returns `rule_drafts`, each with `description`, `operator`, nullable
  `source_id` and `category_id`, `label_ids`, `entry_count`, and `examples`
  with entry ID, description, date, and exact cents. Native restore and
  commits without eligible groups return an empty array.

## Acceptance and verification

- Selected `MARKET NORTH 201`, `Market North 202`, and `POS MARKET NORTH`
  can be classified together as Groceries. Commit offers a Contains draft even
  if their labels differ. An existing or later conflicting category blocks the
  draft, and an unrelated row receives no group classification.
- Two newly added café entries with the same category and labels produce one
  editable Equals draft, even if the case or label order differs. A one-off
  description or conflicting classifications produce none.
- Dismiss leaves the ruleset unchanged. Saving an active draft makes its
  actions available to future import previews. Repeating the original import
  creates no new drafts.

- An earlier import contains `MARKET NORTH 771` and a manual entry says
  `POS MARKET NORTH 115`. Both are uncategorized. A categorized
  `MARKET NORTH 222` offers category precedent. The Contains suggestion
  shows two uncategorized entries, three matches in total, and the same
  uncategorized examples as the editor preview. Saving leaves the two entries
  uncategorized until an explicit history application. A second user's matching
  entries cannot change the count, examples, or proposed category.

- Two matching rules proposing Eating out with overlapping labels produce one
  category and a deduplicated label union. A third rule proposing Shopping produces
  an unresolved category conflict. A source-restricted rule does not match manual
  entries or another source, and another user's rules never contribute.
- A preview followed by a rule edit rejects import confirmation without writing
  entries or a batch. Choosing Uncategorized explicitly resolves a conflict;
  clearing suggested labels is respected at commit.
- Applying a historical Coffee rule fills an Uncategorized entry but preserves a
  manually assigned Shopping category. Existing labels stay. Entry/rule changes
  after preview reject stale application, and applying an already-satisfied rule
  affects zero entries.
- Archiving/restoring a target leaves its rule paused; physical target deletion
  preserves financial entries and unrelated classifications and detaches the rule
  action. Counts and revisions are rechecked before deletion.

`backend/src/rules/matching.rs` tests literal/case/word matching. Synthetic API and
temporary-SQLite cases in `backend/tests/ledger/rules.rs` cover ownership, suggestions,
conflicts, source scope, stale revisions, import baselines, historical previews,
recorded-history suggestions, deletion counts/atomicity, and target lifecycle.
Frontend import tests cover manual precedence across suggestion refresh. Browser journeys define responsive rule
editing, history scans and applications, conflicts, deletion confirmations,
and CSV receipt draft dismissal and saving.

### Categorise evidence and drafts

The scoped queue requests `unsorted=true&evidence=true` from Entries. Each
row's advice combines enabled category rules with exact case-insensitive,
same-source history. At least two classified examples with a meaningful
description are needed for history alone. A matching category rule can stand
alone. Transfers and linked refunds do not support history. Disagreement or
archived history blocks a suggestion and group selection. Correct the row
individually in Focus. Accepting a suggestion sets its category and any label
explicitly staged in Focus. Branch-number variations can open a similar
group and a reviewed Contains draft. They never broaden exact history
or an enabled rule automatically.

An assignment can return a temporary Equals draft for repeats or a Contains
draft for a reviewed group phrase. At least two same-source classified
matches must agree. Check the proposed scope for other categories and active
category rules, including other sources when the draft is source-free.
Review rule opens the ordinary editor. Preview the current definition before
Save. Dismissal changes nothing. Import decisions and existing entries are
never rewritten by saving a rule.
