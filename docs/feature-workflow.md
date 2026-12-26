# Feature work and handovers

Keep one active implementation slice with a concrete user outcome. Continue in
the same chat while its context remains useful; a fresh chat can help with a new
feature, an independent review or an unfinished handover. A new chat does not
require a branch or worktree. Follow [AGENTS.md](../AGENTS.md) for collaboration,
Git authorization, privacy and verification rules. Do not create commits, branches,
pushes or merges without user authorization. Use worktrees only for deliberately
independent parallel work.

## Define and implement

Read the relevant feature spec and clarify only choices that change scope.
Record approved behavior and concrete acceptance examples in that spec; mark
proposals and deferred work explicitly. For UI changes, use the [design principles](design.md)
and concrete synthetic examples to resolve material interaction choices before
implementation. Include desktop/phone and light/dark references when they affect
the design. Keep intentionally maintained design
references under `docs/designs/<feature>/` when needed, linked from the spec.
Never rely on screenshots of real finances or a machine-specific preview path.

Implement a small working slice, add meaningful regression coverage and update
affected documentation. Use the [development guide](development.md#tests-and-checks)
for commands and report executed, unavailable and owner-reported checks separately.
Documentation-only edits need link/anchor and source-consistency checks, as defined
in the root agent instructions.

Review the resulting diff for ownership/CSRF, exact money/date handling, data
preservation, stale state, accessibility and test coverage as applicable. Fix
findings and rerun affected checks. A self-review does not constitute an
independent review; a fresh review is optional for risky changes.

## Working through an epic

Start with the tracker, its linked issues and the latest `dev`. Check for work
already in progress. One implementer owns the integrated result. Work through
the agreed order, finishing one user journey at a time. Capture a baseline
before changes when the issue calls for a comparison.

- Keep relevant checks close to each change. Follow the [verification sequence](../AGENTS.md#verification)
  for commits and the combined full run. A ticket boundary alone does not
  require another full run. Recheck the combined result after fixes.
- When delegated work is authorised, use a fresh reviewer for risky changes
  or a substantial UI journey. Give them the acceptance cases, diff and a
  specific question. Independent read-only reviews can run together. Ask for
  reproducible findings and remaining gaps. The implementer verifies findings,
  makes corrections and requests another look where the risk warrants it.
- Reuse the same context and PR while the work remains cohesive. A draft PR
  targeting `dev` runs [CI](../.github/workflows/dev.yml) on opening and updates
  to its branch. Push useful checkpoints and keep evidence in the PR by issue.
  Record unfinished work once if the session changes.

## Hand off a pull request

When authorized, use a feature branch and target `dev` directly so the PR runs
CI. Group issues when they share a workflow, need integrated verification and
can be reviewed and reverted together. Keep independent or higher-risk work
separate when that makes review safer. Use focused commits for each outcome.

Link each issue to its changes and acceptance evidence in the PR. Verify the
combined diff under the [shared check sequence](../AGENTS.md#verification).
If work spans multiple PRs, test the integrated result before declaring it
complete. Distinguish proposed changes from merged work in the tracker.
The owner reviews and merges. A push to `dev` triggers image delivery.

### Local acceptance

Give the owner the PR branch and tested commit, any setup or migration caveats,
and a short walkthrough with synthetic inputs and expected results. Link the
[local setup](development.md#prerequisites-and-startup) and
[full test command](development.md#tests-and-checks). Identify what CI verified
and leave owner acceptance pending until confirmed. Report unavailable checks
using the [test environment guide](agent-testing.md).

The owner can test the proposed revision locally before merging or check the
integrated `dev` revision afterwards. Record which revision was tested. No
homelab deployment is required. Start the next dependent epic from updated
`dev` after the preceding work has merged. Follow the
[planning convention](product.md#planning-and-versioning) for releases.

## Hand over unfinished work

The feature spec is the durable product record. Only when work is unfinished,
record the remaining work once in the existing tracker or a temporary
`docs/handoffs/<feature>.md`:

- Goal, current state, next action, explicit non-goals and remaining acceptance cases.
- Relevant source/spec/design paths and unresolved decisions.
- Branch/worktree, base commit and current commit state, when applicable.
- Exact checks/results, known findings and synthetic screenshot locations.

Link to existing rules instead of copying them. Delete temporary handover
files when resolved.
Generated Playwright output belongs in ignored `frontend/test-results/`; copy only
intentionally maintained synthetic references into the design documentation.
Keep standing conventions in agent instructions and behavior in specs. Add extra
workflow tooling only for a demonstrated recurring need.
