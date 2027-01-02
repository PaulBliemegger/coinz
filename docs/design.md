# Design philosophy

Status: established direction. [Feature specs](specs/README.md) own detailed
interaction rules and implementation status; the
[development guide](development.md#verification-status) records current verification limits.

See the [proposed workflow and icon references](designs/workflows/README.md) for #44–46. These concepts guide visual decisions while feature specs describe implemented behaviour.

## Warm, quiet, useful

- Lead with the person's task and financial meaning. Transaction description,
  date, and amount come before import record numbers, bank IDs, and filenames.
- Use muted paper surfaces and restrained action colors in each palette.
  System appearance is the default. Keep entry
  rows compact while retaining comfortable spacing between sections.
  Serif headings give character; readable sans-serif text and aligned tabular
  amounts support scanning. Reuse existing tokens and controls.
- Color helps identify states, accompanied by clear words. Use subdued green for
  ready/matched, amber for review, and red for errors/destructive actions. Ordinary
  expenses need no red warning treatment. Never imply spending is moral failure.
- Reveal detail when needed: provenance details, raw import identifiers, and
  technical record references belong in expanded details or actionable errors.
  Keep essential amounts, scope, errors, and duplicate state visible.
- Show contextual controls when they are useful. One primary action per step;
  bulk controls appear after selection. Avoid permanent dashboard toolbars.
- Use the [Coinz voice](#coinz-voice) for low-stakes moments. No streak
  pressure or rewards tied to income or spending amounts.
- Support keyboard and phone use with labeled controls, visible focus, adequate
  contrast, touch targets, and layouts that reflow instead of shrinking text.

## Coinz voice

Coinz is energetic, dry and a little sarcastic. Aim the joke at paperwork,
software or Coinz itself. Never judge a person's spending or assume how they
feel about their finances. Keep it short and give each area one punchline.

The login headline, main page subtitles and Settings introduction draw from
[short alternatives](../frontend/src/lib/voice.ts) on entry. A line can repeat.
Keep it steady through typing, filtering, loading and saves. Page names, button
labels and field labels stay predictable. Placeholders are examples only.

Empty states still say what happened and how to proceed. For example, a Ledger
search with no results can mention checking under the couch, then suggest
another search or a wider date range. A finished rule scan or CSV mapping
can get a small acknowledgment. Keep errors, security instructions, duplicate
decisions, confirmations, save receipts and financial explanations literal.
Budget subtitles are independent of the figures. Commentary on spending against
a plan is deferred.

## Import and entry interactions

Keep imported transactions readable as entries, rather than exposing the CSV's
row structure as the primary interface. Put review decisions before ready items,
and keep the final action within reach. The
[CSV review spec](specs/csv-import.md#review-interface) owns grouping, selection,
and duplicate decisions; [import history](specs/import-history.md) owns removal
previews and edit protection.

Entries should read like a notebook at rest. One pencil opens the transaction
editor, with category and label shortcuts still available on the row. Whole-row
feedback makes selection clear. Motion should
support that feedback without moving the text or controls. See
[ledger interactions](specs/manual-ledger.md#direct-editing-selection-and-provenance)
for selection, animation, editing, and deletion rules.

Overview summarizes the month. Ledger shows the records behind the figures.
Keep the displayed period prominent and the scope of actions explicit. The
[reporting spec](specs/reporting.md) owns dashboard layout, the centered month
picker, filters, and pagination.

The approved [Guided selection design](specs/import-profiles.md#approved-interaction-design)
extends import setup with table-header mapping and description editing in review.
The spec records the implemented interaction so future work does not depend on a
chat-only prototype.

## Small view preferences

A considered default is part of the product. Keep a compact preference entry
point; add an option only after a recurring need appears. Appearance and selection
visibility are small personal preferences, not a layout or theme builder.
Essential touch and keyboard controls must remain available regardless of visual
hiding. The [ledger spec](specs/manual-ledger.md#appearance-and-user-menu) owns the
current user menu and appearance behavior; selection visibility is defined in its
[interaction section](specs/manual-ledger.md#direct-editing-selection-and-provenance).
Do not add nonfunctional controls for future settings or export.

## Evolution

See [reporting](specs/reporting.md) for navigation and
[CSV import](specs/csv-import.md) for the import workspace.

Compare concrete designs with synthetic data, pick the interaction that feels
clearest, and implement one slice at a time. Update the affected feature spec
when a proposal becomes behavior; remove superseded proposals here instead of
collecting a second roadmap. Favor a quiet ledger over configurable layouts or
an elaborate design system.

The palette picker and approved three-coin mark are implemented. The
[ledger spec](specs/manual-ledger.md#appearance-and-user-menu) owns the picker,
Settings, and appearance behavior. The three-coin mark uses comic outlines
and muted hologram fills. The favicon adds a pale rounded background for
contrast in browser tabs. The [Progress proposal](designs/workflows/progress/README.md) uses real statistics and optional milestones without XP or levels.

Open the [interactive palette study](designs/appearance/coinz-palettes.html)
locally to compare the five palettes. Use Clay / Mushroom and Lavender /
Graphite first. The study shows the earlier coin illustration; use the
[finished coin mark](designs/appearance/coinz-finished-logo.html) for the
approved three-coin shape and texture. Both previews use synthetic examples.

## Visual refresh

The [Ledger reference](designs/appearance/coinz-ledger-reference.html) records the
approved direction with synthetic data. Open it locally, choose Clay / Mushroom
or Lavender / Graphite and Light or Dark, then open the editor with the study
control or the pencil on Market Hall. Resize the window to compare the
desktop panel and phone sheet. The reference starts with one selected example
transaction and shows the three-coin mark at 16 and 32 pixels.

Use one collapsible desktop sidebar. Group Overview, Trends and Budget above
Transactions (Ledger, Categorise, Imports) and Organise (Categories, Labels,
Rules). Keep Settings separate at the bottom. Dividers and individual icons
preserve grouping in the collapsed rail. The phone bottom bar exposes the
four frequent destinations and More opens the rest above the bar. Keep
content and keyboard focus clear of the bar. Import CSV and Add transaction
remain beside or below the page heading. Imports shows history first with a shortcut to profiles.
Keep mapping samples beside their fields and the scrollable header table
available. Organise opens creation forms on demand. Ledger shows bulk actions
after selection. First, Last, Previous and Next navigate results. Sort sits
beside the period and matching count. Sorting resets to page one. The refresh uses a monospace page
title, wordmark, filter labels, and amounts, with system sans-serif for text and
control labels. The
[finished-logo study](designs/appearance/coinz-finished-logo.html)
remains the reference for the stack's shape.

Budget uses the palette's card surface for expected income, savings, the saved
summary, and the category list. The annual budget comparison uses that same
surface with a tinted selected row.

The editor slides in from the side on desktop and rises on phones. Selected
rows change their background and outline without moving their contents.
Saving plays a short, silent coin animation. Reduced motion disables these
effects.

## Transactions on phones

Give each destination a visible heading, including the three Organise pages. Keep search,
period, sort, matching count and all-page figures above the list. At 760px and below
use an inline Filters disclosure so date controls and classification pickers share
one focus sequence. Applied chips remain outside the collapsed controls. Keep the
pencil and selection targets 44px and align signed amounts on the right.

Give Expected income, Set aside for savings and Category targets equal headings
and surfaces. Open each editor independently. Keep the saved allocation above
the draft. Group recorded comparisons below it with a visible cutoff and separate pending income.
