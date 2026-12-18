---
name: coinz-feature
description: Implement a Coinz feature, bug fix, or UX slice from a GitHub issue or agreed request. Use it to decide when to extend existing code, fix a shared cause, or refactor, and to keep the behavior, specs, and verification aligned.
---

# Implement a Coinz feature

Read the issue (including any decisions in comments), the applicable [repository instructions](../../../AGENTS.md), and the affected specs. The [feature workflow](../../../docs/feature-workflow.md) covers collaboration and handoff. Inspect the current entry points, shared helpers, and nearby tests before choosing what to change.

Pick one complete user journey with a concrete acceptance example. For a bug, reproduce it with synthetic data or capture it in a focused failing test when practical. Ask only when the answer changes the user-visible flow, data handling, or release scope. Make routine implementation choices and keep progress updates brief.

## Choose the size of the change

- **Extend the existing flow** when its behavior and boundaries already fit. Reuse its controls, operations, and validation, and follow the action through the normal entry point.
- **Fix the shared cause** when multiple callers rely on an incorrect rule or state transition. Confirm what those callers need and cover the affected behavior. If the operation already succeeded, fix the display or refresh path without inviting another submission.
- **Refactor locally** when the requested slice would otherwise duplicate an important rule, mix responsibilities that need separate tests, or leave inconsistent behavior across entry points. Keep unrelated cleanup out of the slice. If a wider rewrite is genuinely required, explain the concrete dependency and confirm the expanded scope.

## Finish the slice

- When a comment is needed to explain confusing control flow, a workaround, or a rule callers must remember, first see whether clearer code, a direct fix, or an enforced invariant can remove the need for it. Make that fix when it fits the slice. Keep comments for reasons the code cannot express, such as an external constraint or a deliberate tradeoff. Remove comments made stale by the change.
- Update the [authoritative spec](../../../docs/specs/README.md) in the same change when observable behavior, an API contract, or a supported workflow changes. Replace superseded behavior and add a concrete acceptance example where it helps. Layout and copy alone need a spec edit only when they change a meaningful interaction. Follow the repository instructions for architecture and development docs.
- Run the smallest relevant checks while iterating and add regression coverage for meaningful fixes. Before handoff, follow the repository verification requirements, including synthetic desktop and phone visual review for UI changes. Report the checks that ran and any that were unavailable.
