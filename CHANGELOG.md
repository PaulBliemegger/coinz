# Coinz changelog

## v0.2.0

- Choose EUR, USD, GBP or CHF before saving financial data. Existing accounts keep EUR. Coinz files carry the currency and reject mismatched restores.
- Choose date and number formats in Settings. Type dates in the selected order or use the calendar.

- Record consecutive purchases with Shift+F2. Review spending by category, follow trends and copy monthly plans.
- Mark transfers and link partial refunds to purchases. Spending reflects refunds in the month received.
- Map an optional CSV Category column, inspect duplicate candidates, undo an import and review rule suggestions.
- Restore a complete account from a previewed backup or move entries and settings separately. Local password resets invalidate existing sessions. Operators can list users, reset an account or delete it after reviewing the data counts.
- Check the version in Settings and pin the multi-platform image by digest.

Before upgrading from the v0.1.0 schema baseline, stop writes and verify a restorable copy of the database and the previous image digest. Startup applies migrations automatically. Roll back with the previous image **and** its matching pre-upgrade data. See [deployment](docs/deployment.md#upgrade-checklist).
