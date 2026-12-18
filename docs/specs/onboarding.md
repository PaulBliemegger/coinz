# Account setup walkthrough

Status: implemented.

The first sign-in after the walkthrough becomes available opens a dedicated setup
screen for every account. Existing accounts with entries or settings can choose
**Finish setup** immediately to reach Overview. Completed accounts open their
normal destination on later sign-ins.

**Finish later** from any step opens Overview, where **Resume setup** returns to
the next unfinished step. The account stores completed decisions and pause
state across refresh, sign-out, and devices. File previews and unsaved starter
choices are kept only while their current step is open. The interface focuses
the new step heading for keyboard users.

## Appearance

Select the [account currency](manual-ledger.md#regional-preferences-and-currency)
before restoring settings or recording entries. The selection saves immediately
and survives deferring setup. Locked accounts show their existing currency.

Preview and confirm a palette, or continue with the current palette. Sage / Chalk
and System mode are the defaults without a browser preference. A saved browser
preference stays in effect, and a fresh browser can use the completed onboarding
palette from the account. The same palette picker remains in Settings.

## Restoring settings

The settings step describes what Settings JSON carries and explains that Entry
CSV restores transactions separately. Empty accounts can preview and confirm a
Settings JSON file through the [standard restore flow](data-portability.md#settings-json),
or choose **Start fresh**. Invalid or canceled previews leave the account on the
same step with both paths available. Populated accounts can skip the restore;
the empty-account guard is checked again inside the write transaction.

A successful restore advances to **Settings restored** in the same transaction,
including when the settings file contains no records. Refreshing then shows
**Restore entries** or **Go to Overview**. Both finish setup. Only **Restore
entries** opens the normal [Entry CSV review](data-portability.md#workflow-and-scope).
Starter items are skipped on the restore path.

## Starter items

The fresh path offers individually selectable starter categories and optional
labels. Apply selected items or choose **Start empty** to finish and open
Overview. Choices are inserted together with the completion record. When the
account already has categories or labels or has previously completed their setup,
this step offers completion without inserting items. **Choose defaults** remains
available in [Organise](classification.md#core-management-and-setup).

## API and verification

- `GET /api/onboarding` reads the authenticated account's step, deferred state,
  selected palette, and current eligibility for restore and starter choices.
- `POST /api/onboarding` handles appearance confirmation, fresh setup, starter
  selection, finishing, deferring, and resuming using the current saved step.
- `POST /api/onboarding/restore-settings` accepts the standard Settings JSON shape
  and advances an active restore step on success. Setup progress does not travel
  with Settings JSON or Entry CSV.

Rust integration tests cover independent accounts, CSRF, a fresh session resuming
progress, invalid starter rollback, the empty snapshot restore and repeated
attempt, and existing settings. The [baseline tests](../../backend/tests/schema.rs)
verify that onboarding alone leaves currency unlocked. Desktop and phone Playwright journeys cover palette, empty and selected
starters, pause and login, cancel and retry, both restore destinations, immediate
completion on a populated account, and keyboard focus.
