import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  readBudgetDraft,
  retainBudgetDraft,
  setBudgetDraftOwner,
  type MonthlyDraft,
} from '../src/lib/features/budgets/draft.ts';

test('one draft resumes for its owner and is cleared by logout and owner changes', () => {
  const draft: MonthlyDraft = {
    month: '2026-11',
    asOf: '2026-11-24',
    revision: 3,
    savings: '300',
    categories: [{ id: 'food', amount: '333' }],
    income: [],
  };
  setBudgetDraftOwner('alice');
  retainBudgetDraft('alice', draft);
  setBudgetDraftOwner('alice');
  const resumed = readBudgetDraft('alice')!;
  assert.deepEqual(resumed, draft);
  resumed.categories[0].amount = '999';
  assert.equal(readBudgetDraft('alice')!.categories[0].amount, '333');
  assert.equal(readBudgetDraft('bob'), null);

  setBudgetDraftOwner(null);
  retainBudgetDraft('alice', draft);
  setBudgetDraftOwner('alice');
  assert.equal(readBudgetDraft('alice'), null);

  retainBudgetDraft('alice', draft);
  setBudgetDraftOwner('bob');
  retainBudgetDraft('alice', draft);
  assert.equal(readBudgetDraft('bob'), null);
});
