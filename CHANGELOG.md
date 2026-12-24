# Coinz changelog

## v0.2.0

- Choose EUR, USD, GBP or CHF before saving financial data. New accounts default to EUR. Coinz files carry the currency and reject mismatched restores.
- Choose date and number formats in Settings. Type dates in the selected order or use the calendar.

- Record consecutive purchases with Shift+F2. Review spending by category, follow trends and copy monthly plans.
- Mark transfers and link partial refunds to purchases. Spending reflects refunds in the month received.
- Map an optional CSV Category column, inspect duplicate candidates, undo an import and review rule suggestions.
- Restore a complete account from a previewed backup or move entries and settings separately. Local password resets invalidate existing sessions. Operators can list users, reset an account or delete it after reviewing the data counts.
- Check the version in Settings and pin the multi-platform image by digest.

- Reject malformed CSV quotes and conflicting bank matches. Protect restored income receipts during import removal and validate portable references before saving.
- End stale tabs on a session switch, check entry revisions before edits and deletion, and retry interrupted manual saves from the open editor. Budget refreshes after Settings restore and keeps unsaved drafts.
- API clients editing existing entries must send the [displayed revisions](docs/specs/manual-ledger.md#direct-editing-selection-and-provenance).

**Breaking database change.** v0.2.0 establishes the definitive migration baseline.
All older histories, including six-migration development builds, require a
separate empty volume. Keep the old image and verified backup for rollback.
Follow the [transition procedure](docs/deployment.md#upgrades-that-require-a-clean-database).
Legacy EUR Settings JSON followed by Entry CSV preserves category and label
assignments but omits original import history. Future schema changes use
incremental migrations.
