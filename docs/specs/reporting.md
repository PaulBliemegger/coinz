# Dashboard, Insights and Entries

Status: implemented. Automated evidence is described below; executed checks are recorded in
[verification status](../development.md#verification-status).

## Large amounts

Keep the sign, currency and cents together when space is tight. For example,
the [CHF journey](../../frontend/e2e/onboarding.spec.ts) checks that
−CHF 90,071,992,547,409.91 fits on one line in Overview and Ledger net totals
at 320 and 1024 CSS pixels. Ledger can stack totals and the spending chart
can put a long total below the ring.

## Home dashboard

The collapsible desktop sidebar links to Overview, Trends, Budget, Ledger,
Categorise, Imports, Categories, Labels, Rules and Settings. On phones use
Overview, Ledger, Categorise, Budget and More. The Categorise badge counts
eligible entries across all history. Ledger shows a separate scoped count.
Desktop puts the coinz mark and global Add transaction and Import CSV
actions above the grouped links. Account controls and Settings sit at the end.
The phone heading has a single inline + opening the two actions in a sheet.
The inline placement keeps the Ledger and queue controls clear. More contains
Settings and the account controls. Cancelling a global action keeps the
originating view and queue choices.
Use the sidebar or bottom bar to switch views. Keep the selected month
between Overview, Trends and Budget. Each transaction and organisation page
has its own visible heading. The active link follows the route and section,
including direct links, Back and Forward. The shell
remains visible during navigation, including Back and Forward, while the
destination shows its loading state.

`/` opens a dashboard after login. A month picker defaults to the browser's current
calendar month. It leads with recorded monthly spending, income, net, and entry count, beside a
read-only monthly plan on desktop and above it on phones. The recorded entry count opens Entries
with the selected month's inclusive dates and all entry types. Annual spending
and the monthly time series live in Trends.
While the selected month loads, Recorded activity keeps its heading and rows in
place, with placeholders for figures and the entry count. The Monthly plan can
load independently. Figures appear with a short fade when the browser allows
motion. A refresh of the current month keeps the displayed figures until updated
figures arrive or an error is shown.
Spending by category keeps its heading and reserves the previous result's space
while another month loads. Amounts and entry links appear for the selected month
when its result arrives.

The month control is centered above the summary. Previous/next arrows move one
month, including across years. Clicking the month opens a compact month-only
picker with year arrows, a directly editable year, and twelve month buttons.
Browsing years does not change the report until a month is chosen. This month
returns to the browser's current calendar month. Supported years are 1–9999;
navigation stops at the boundaries. Invalid/empty years disable month selection.
Choosing a month, Close, or Escape closes the picker and returns focus to its
trigger. Clicking or tabbing outside dismisses it without moving focus back.
Opening focuses the selected month; arrow keys move between month buttons
(up/down by one three-column row), and Home/End reach January/December.
Native controls supply tab/activation behavior; no day-calendar dependency is needed.

Figures use ordinary recorded income/expenses, including future-dated records.
Recorded figures describe ledger activity. The plan panel leads with the
difference between category targets and recorded spending in those categories.
The recorded and target amounts remain visible for context. An income comparison
uses total recorded and expected income. Receipt matching and pending income are
shown per expected-income item in the planner. Spending with no target
(including Uncategorized) and planned savings appear below the comparisons.
The panel uses the full calendar month, including future-dated records, matching
the period of the activity summary. A missing saved plan offers Create plan. Overview and Trends show the month-end cutoff beside the comparison. The selected month carries through report and Budget links and browser history. An
explicit zero target participates in the comparison. Edit plan opens the
displayed month's editor, with Budget's own Recorded through default.
The latest entry date and latest recorded import time are separate facts. There
is no inferred last-import date for legacy imports lacking batch history.

Import CSV and Add transaction appear above the month picker. The Latest entries preview
shows the five newest entries across all dates, read-only; a View all link below
opens all history in Entries. Manual additions/imports refresh the current view
without switching its selected month or silently restricting it to a source.

## Insights

`/insights` is available as Trends. The calendar-year income and spending chart
and exact-figures table lead, with the calendar year's recorded spending total.
Budget performance shows all twelve months of the calendar year. Each row
compares recorded spending in categories that have a target that month with the
sum of those targets and leads with the difference. An excess is labeled Over,
a positive remainder is Left for current or future months and Under for completed
months, and equality is At target. Overview uses the same labels. Over is red
and Under is muted green, with the text carrying the meaning. Spending without a category target is shown separately, including Uncategorized.
A saved plan without category targets reads No targets set. A month without a
saved plan reads No plan. An explicit €0 target participates in the comparison. The category
trend and selected completed-month average provide deeper analysis. The monthly
spending split includes a linked list of category amounts.
Selecting a month in Budget performance expands a read-only comparison directly
below its annual row. Only one month is expanded at a time; selecting it again
collapses it. The comparison lists categories with targets or recorded spending,
their saved targets, recorded expenses and differences, plus spending without a
target including Uncategorized. Its amounts use the full calendar month, including
future-dated entries, matching the annual report. Missing plans and explicit zero
targets retain their ordinary meaning. Category spending and total-spending links
open scoped Entries. Edit [month] plan opens Budget for that month. Receipt
management and editing take place in Budget. Loading and errors hide stale monthly
details and expose Retry. Changing calendar year closes an expanded month from the
previous year.

Explore Trends opens Trends with Overview's selected month.
Direct navigation defaults to the current calendar month. A valid `month=YYYY-MM`
URL parameter selects that month; malformed/out-of-range parameters fall back to
the current month. Loading/errors hide old figures; session expiry returns to login.
Two annual trend charts show income versus expenses and expenses for a selected
category. Label analysis and automatic period-change comparisons remain proposed.

### Annual charts and monthly expense splits

A Calendar year control selects January–December for both annual graphs, placed
above the income and expenses chart. Category spending over time has a radio
group named **Trend category**, styled like Entries' period pills. Choices include
Uncategorized, archived and unused categories, wrap on narrow screens, and support
native radio keyboard navigation. The choice changes only the category series.
Year overview reserves room for the annual total while loading. An in-flight
category change keeps the annual activity chart visible and reserves the category
chart area while its new figures load.

The month picker lives inside Monthly spending splits, below the category chart.
Changing that picker affects only the spending splits and their average-month
selection. Crossing years resets those average defaults to the split's new year
while the annual charts and Budget performance retain their selected calendar
year. The split picker keeps its position and focus across a year change, and
loading preserves the chart space. Updated report content fades in briefly when
the browser allows motion. Selecting a year at the top or a month in annual activity/Budget performance
also sets the split month for convenient drill-down. The category chart retains
its explicit January–December scope. Spending splits retain amounts and percentages;
budget differences are available in the expanded Budget performance comparison.
Range selectors have been removed from the UI; the earlier rolling API remains
available for compatibility.

Income and expenses use paired bars on a common scale; category expenses use a
separate scale. Y axes expose account-currency ticks and horizontal grid lines. Steps start
at 50 currency units and increase to keep at most five readable intervals. Exact-figures tables
retain their headings on phones and scroll within their containers, as do charts.
The category chart labels recorded spending with its exact amount. A short
horizontal line marks the selected category’s monthly target on the same scale,
even in months without spending. An explicit €0 target sits on the baseline.
Unset targets and Uncategorized have no marker. The income and expenses chart
shows recorded activity only.
On narrow layouts, annual charts scroll to the selected month when opened or
when the month changes.
All recorded calendar-period entries, including future-dated records, are included.
The current month is marked In progress and later months Future. There is no
extrapolation or automatic comparison of partial and complete months.

The selected month and average month each have a spending doughnut. They sit
side by side where space permits. The average explicitly lists its selected completed months
from the same year. Defaults include completed months with recorded entries;
this is not proof of complete coverage, and the user can deselect partial history.
Current/future calendar months cannot be selected. Empty completed months can be
included explicitly as zero; an empty selection has no average. Changing split months
within the year preserves the selection; changing the split's year resets it. Each chart has
exact category amounts/percentages and consistent colours keyed to the catalog.

The backend divides combined category expenses by the selected month count.
The total is rounded half-up to cents; largest-remainder allocation distributes
rounding cents among categories so slices sum exactly to that average total.
Labels never multiply amounts. Archived and Uncategorized spending remain
included. Charts use backend cents; only visual ratios become floating-point.

Annual income and expense bars select the corresponding month and take the user
to its row in Budget performance and expand that month's comparison. Selecting
a month in that table also updates the spending split. Links in the annual exact figures table open Income or
Expenses in Entries. Category chart bars and pie links open Expenses with the
corresponding category selected.
Average links include the exact selected month set, including gaps. Entries shows
that set explicitly, combines it with its other filters, and clears it on an
explicit period/date change. Clear month selection removes only that constraint.
Totals in Entries are actual combined expenses, rather than a monthly average.

Each report endpoint reads one owned snapshot. Loading/errors hide stale chart
figures and expose Retry; superseded requests are ignored. These are records and
averages, not forecasts, completeness guarantees or bank balances.

## Spending by category

Implemented.
Below the monthly totals, Home shows spending for that selected calendar month
as ranked horizontal bars. Each row shows the category name and exact recorded
account-currency amount. Once the month's plan data loads, a targeted row shows the difference
and target, and other rows show No target. For example, €320 recorded against a
€400 target shows €80 left during the current month. Every category with recorded
spending appears immediately. Overview shows the
number of active categories without spending, including income-only categories,
and uses two columns for the bars where space permits.

Spending includes expenses less [linked refunds](manual-ledger.md#transfers-and-refunds).
It can be negative. Internal transfers and ordinary income never enter this figure.
When any bucket is negative or the total is zero, show signed amounts without
percentage shares. Average splits round the signed total to nearest cents
(half away from zero) and distribute the remaining cents by largest remainder. Uncategorized is a fallback bucket; archived categories
remain included and marked Archived. Label overlap never multiplies amounts.
All bucket amounts sum exactly to the monthly spending total from the same read
snapshot. Shares are rounded to one decimal using integer arithmetic and may sum
to slightly more or less than 100%. Bars use shares of the whole month. Overview shows a doughnut alongside the bars
on wider screens and below them on phones. It uses the same snapshot and total,
shows all categories, and links to the same calendar-month expenses. Bars and slices share category
colours. Bar lengths and doughnut slices still represent spending shares.
Trends' spending splits retain exact percentage labels. Hover or keyboard focus
emphasizes the same category in both views. With no spending, show an
explicit empty state.

Each bar opens Entries with the month's inclusive dates, that category (or
Uncategorized), and Expenses entry type selected. Selected archived categories
remain visible in the filter choices. A separate Uncategorized count/amount link
appears below the bars when there are uncategorized expenses. These are spending-entry
counts, not counts of all income and expenses. Entries' income total is zero for
this drill-down; users can change Entry type to All or Income explicitly.

## Entries

`/entries` is the separate workspace. Rounded radio pills select Current month,
Year, or Custom. Current month uses the browser's calendar month; Year defaults
to its current year and accepts years 0001–9999. Custom offers optional From and
Through dates, both inclusive; leaving both blank means all recorded history.
The default navigation entry is Current month. Dashboard View all uses Custom
with blank dates. No Source filter is displayed.

Submit Search to apply a case-insensitive description substring (up to 200
characters). Search is literal: `%` and `_` do not act as wildcard operators.
SQLite's built-in lowercasing handles ASCII case; full Unicode case folding is
not promised. Newest first sorts by date, creation time, then ID, all descending.
Oldest first reverses each key. Highest amount first sorts by absolute amount
with newest-first tie breaks, so a −€120 expense sorts ahead of +€80 income.
Changing sort returns to page one.

Entry type defaults to All, including transfers. Expenses selects purchases
and linked refunds. Income selects ordinary credits only. Its segmented control sits beside the compact Categories and
Labels pickers below period/search controls. It combines with period, search, categories and labels,
resets pagination on change, and scopes both the rows and all-result totals.
Initial URL parameters `label_ids`, `category_ids`, `uncategorized`, and `entry_type` restore
the corresponding visible filters for chart drill-downs, alongside `start`/`end`.
The API value for Expenses remains `spending`. The
[classification spec](classification.md#filtering-and-totals) owns picker behavior
and active-filter chips.

Spending by label on Overview opens that month’s expenses in Ledger. Active
label chips can be removed or combined. Match any counts each purchase once
even on later pages. Labels overlap, so their separate totals are not additive.
On phones Filters reveals period, type and classification controls. Show results
collapses the controls. Reset restores the current month and removes inherited scope.

Pages contain 25 entries. First and Last jump to the endpoints and Previous and
Next move one page. Totals/count describe **all matching entries**, not
just the current page. Changing filters/search resets pagination and selection;
page changes and successful reloads clear selection. Bulk selection/deletion
applies only to displayed entries. Direct field editing and the adjacent bin
confirmation follow the [manual ledger](manual-ledger.md).

Loading/error states hide old financial results so stale numbers cannot appear
under newly selected filters. Superseded responses are ignored. Empty filters
show a useful empty state. Page requests beyond the result set clamp to its last
page after deletions. No all-results bulk deletion is offered: use
[import history](import-history.md) for removing an import across pages/months.

## API and acceptance evidence

An import receipt can open Ledger or [Categorise](classification.md#categorise) with `import_batch=<UUID>`. The filter
shows only live entries added by that owned batch and applies to both the list
and its totals. Clear import filter returns to the other selected filters.

- `GET /api/entries?start=YYYY-MM-DD&end=YYYY-MM-DD&q=…&page=1&page_size=25`
  returns `{ entries, totals, unsorted_count, page, page_size, pages }`. Dates/search are optional;
  omitted dates mean all history. Page sizes are 1–100. Optional `sort` accepts
  `newest` (default), `oldest`, or `highest`. `totals` contains cents
  strings `income_cents`, `spending_cents`, `net_cents`, and `transaction_count`.
  Optional `entry_type` accepts `all` (default), `spending`, or `income`.
- `GET /api/dashboard?month=YYYY-MM` returns `month`, `monthly`, `yearly`, twelve
  `months` with the same totals, `latest` (five), `latest_date`, and `latest_import`.
  `spending_categories` contains the selected month's nonempty buckets, descending
  by spending with case-insensitive name tie-breaking. Each has nullable `category`
  (the catalog item; null means Uncategorized), signed `spending_cents` string,
  `entry_count`, and one-decimal `share_percent` string or null when undefined.
- Reads are session-owned and use one SQLite snapshot per response. Financial
  aggregation remains exact checked integer arithmetic on the backend.
- `GET /api/insights/trends?year=YYYY&category_id=…` returns
  `{ category, months }` with January–December. The legacy `month` plus optional
  `months=6|12` rolling form remains accepted; it cannot be combined with `year`. Omitted
  `category_id` selects Uncategorized; a supplied ID must be an owned category
  (including archived). Each chronological month has the usual totals plus
  `category_spending_cents` (a string) and `category_entry_count` for expenses only.
  `category_target_cents` is a cents string for a saved category target (including
  `"0"`) or null when absent.
  No label join or financial floating-point aggregation is used.
- Legacy monthly `/transactions` and `/summary` reads remain available; the new
  screens use the explicit reporting endpoints.

Small synthetic regression fixture (`backend/tests/fixtures/import-regression.csv`):
16 records span October/November 2026. Across both months,
spending is €2,024.03; November is €1,063.79. A five-row API page must still report
16 matches and €2,024.03. November's inclusive range excludes October. Another
user's entries affect none of these figures. Invalid/reversed dates are rejected.

`backend/tests/ledger/reports.rs` covers those cases, literal search, page separation,
dashboard year/month totals and the supported maximum year. The desktop/phone
journeys in `frontend/e2e/ledger.spec.ts` cover navigation, filters, pagination,
editing, selection reset, month-picker navigation/keyboard/boundaries and screenshots.
[Categories and labels](classification.md) defines implemented classification
filters/entry display and proposed comparison reports.

Category-report integration cases additionally cover month boundaries, exact sums,
income exclusion, two-user isolation, archived/unused categories, overlapping
labels, empty/income-only periods, drill-down totals across pages, rounded shares,
and cents above JavaScript integer precision. `frontend/tests/category-spending.test.ts`
covers drill-down dates including leap years, years 0001–0099 and 9999.
`frontend/e2e/insights.spec.ts` defines desktop/phone category layouts, the empty-category count, archived
and Uncategorized drill-downs, visible filters, empty state, and screenshots.
It also defines Home-to-Insights month preservation, full category visibility and
navigation state. The expanded public [demo CSV](csv-import.md#acceptance-examples-and-evidence)
has independent import/rule/report/repeat/overlap acceptance coverage.
Trend integration cases cover rolling year boundaries, missing months, category
and income separation, label overlap, archives, ownership/authentication, invalid
filters, years 0001/9999, large cents and monthly overflow. Frontend trend-display
tests cover exact chart scaling, calendar markers and income drill-down boundaries.
The Insights browser journey additionally defines range/category selection,
read-error recovery, chart/table drill-down and responsive screenshots. The
synthetic comparison includes November (€50 recorded against an explicit €0
target), December (€0 in targeted categories and €999 outside targets), and
unplanned October. The same journey covers one expanded comparison at a time,
collapse, monthly read-error retry, scoped entry links, edit navigation, and
phone overflow in the expanded panel.

- `GET /api/budgets/yearly/{YYYY}` returns twelve owned month rows from one
  snapshot. Target, spending against targets, and remaining are nullable cents
  strings. Spending with no target is always a cents string. Like the annual
  chart, it uses the full calendar year including future-dated entries.

- `GET /api/insights/split?month=YYYY-MM&as_of=YYYY-MM-DD&average_months=…`
  returns current/average slices and totals, selected months and twelve month
  choices with eligibility/entry counts. Omit `average_months` for defaults; an
  explicit empty string selects no months. Dates are calendar dates and eligibility
  is based on the browser-supplied as-of date.
- Entries additionally accepts `months=YYYY-MM,…` (up to twelve distinct valid
  months) for exact-set drill-downs. All other filters still intersect normally.

Year/split integration evidence includes full-year bounds, explicit gapped month
sets, empty selections, completed-month validation, two-user isolation and balanced
cent rounding. Frontend axis tests verify readable bounded account-currency ticks.
