# Synthetic import workflow

All entries and merchant-style descriptions here are invented. Use these files
only in a synthetic development runtime. `demo.csv` has 106 entries across
September–November 2026; `demo-overlap.csv` repeats three November entries and
adds a single €16 cinema expense. Exact expected monthly totals live in the
[import spec](../../docs/specs/csv-import.md#acceptance-examples-and-evidence).

Use a fresh source for this version of the demo. Its `demo-v2-` IDs differ from
the old 16-entry example, so importing it alongside the old file does not replace
or deduplicate the earlier dataset. No existing user data is reset automatically.

## Quick categorisation check

Start [the local demo](../../docs/development.md#local-demo-accounts) and open
Import CSV. Expand **Optional source**, choose **Synthetic demo source**
and use the **Demo CSV** profile for each file.
Use the same source when repeating a file so the external IDs match.

1. As `ready`, import [quick.csv](quick.csv). Expect seven new entries. The
   identical coffee purchases have distinct IDs. Open **Categorise this import**
   and switch to List. Expand Green Market, select the group and exclude one
   purchase. Assign Groceries to the other two. Five entries remain. Undo
   returns the count to seven.
2. As `rules`, import the same file. Both coffees and the Stadtmarkt purchase
   have suggestions. Accept the defaults to leave four entries for Focus.
   Import again in this account and all seven should be known.
3. As `inbox`, preview [demo-overlap.csv](demo-overlap.csv). Three entries
   are known and the cinema purchase is new. Use [demo.csv](demo.csv) on
   `ready` or `rules` for a larger import.

## Try settings restoration and column mapping

In a synthetic **empty account**, choose Settings → Your data → Settings JSON
file, select [demo-settings.json](demo-settings.json), and preview and restore it.
The preview shows 5 categories, 4 labels, 1 source, 2 profiles, 5 rules and
2 monthly budgets. Expected income items have no receipt links. Settings restoration cannot merge into
an account that already has entries or setup. These files are synthetic examples,
not an export of an account or a matching portable entry snapshot.

Import [demo.csv](demo.csv) using the restored `Synthetic demo source` and
`Demo CSV` profile. The restored rules suggest the classifications described
below. Alternatively, import [demo-mapping.csv](demo-mapping.csv) with the
`Demo composed description` profile to exercise multiple description columns:
its first description becomes `Morgenrot coffee — Flat white — Table 4`, and
the second skips the blank detail. These two rows are separate synthetic entries,
not duplicates of the main demo. Review before committing.

## Try the full flow

1. If you did not restore the example settings, in Organize choose useful default categories and labels, or create your own.
   Create a `Salzburg weekend` label if you want to explore that occasion later.
2. The example settings include these rules. If setting up manually, create any
   of them in Organize → Rules using **description contains** with the literal
   text below. Leave the source restriction unset.

   | Description contains | Category | Labels |
   | --- | --- | --- |
   | `Morgenrot coffee` | Eating out | Discretionary |
   | `Stadtmarkt Lebensmittel` | Groceries | Essential |
   | `Rent and service charges` | Housing | Essential |
   | `subscription` | Leisure | Subscription |
   | `Salzburg` | Vacation | Salzburg weekend |

3. Import `demo.csv`. If setting up manually, create a source and profile, mapping Date → `date`,
   Amount → `amount`, Description → `description`, and optional transaction ID →
   `external_id`. Default comma/ISO-date/decimal-point settings fit this file.
4. Review suggested classifications. Some entries deliberately remain
   Uncategorized so that per-row and bulk labeling can be exercised. Change an
   assignment manually to check that your choice survives rule suggestions.
5. Import, then open Overview and select September, October or November 2026.
   Drill into a category and check the selected dates and Expenses filter. In
   Trends, select November to compare its plan with October.
   September includes a small Salzburg trip and has no saved plan. October and
   November have different targets and savings reservations. November's Eating
   out target is explicitly €0, and its plan includes freelance income.
6. In Entries, try the Subscription or Salzburg weekend label filter, matching
   any/all labels, and removing or clearing filters. Search for `Flat white`:
   each month has two legitimate identical purchases on the 7th, with distinct IDs.
7. Reimport the unchanged file into the same source: all 106 entries are known.
   Import `demo-overlap.csv`: three are known and only the new cinema entry is added.
8. Edit a description or label, then review import-history removal to check the
   edited-entry protection. Preview a rule against history before applying it.

The CSV has no category/label columns; those are assigned through rules or import
review. It contains ordinary income and expenses, not transfers, linked refunds,
opening balances or forecasts. Dates are fixed, including later-in-month dates;
recorded figures are not proof of complete coverage.

## Two-year demo for Trends and Budget

Use a separate user in your synthetic dev instance. Restore
[two-year-demo-settings.json](two-year-demo-settings.json) into the empty account,
then upload [two-year-demo.csv](two-year-demo.csv) through Import CSV. Coinz
recognizes its native CSV header. Preview and import the full file to restore
the saved categories, labels, source assignments and expected-income receipts.

The snapshot has 500 entries spanning January 2025 through December 2026,
13 categories, 7 labels, 2 sources, 2 profiles, 4 rules and 22 monthly plans.
April 2025 and March 2026 deliberately have no plan. November 2026 has an
explicit €0 Eating out target. Seasonal travel, variable groceries, freelance
income, recurring costs and occasional uncategorized purchases give the annual
reports and ledger filters different patterns to explore.
