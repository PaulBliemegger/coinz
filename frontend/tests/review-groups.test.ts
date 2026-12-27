import { rankCategories } from '../src/lib/features/categorise/shortcuts.ts';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { reviewGroups } from '../src/lib/features/categorise/groups.ts';
test('list uses literal phrases and exact repeats within one source, without grouping generic card text', () => {
  const rows = [
    'CARD PAYMENT',
    'card payment',
    'Market North 101',
    'Market North 102',
    'Deli',
    'DELI',
    'Deli',
  ].map((description, i) => ({ description, source_id: i === 6 ? 'other' : null }));
  assert.deepEqual(reviewGroups(rows), [
    { phrase: 'Market North', rows: rows.slice(2, 4) },
    { phrase: 'Deli', rows: rows.slice(4, 6) },
    { phrase: 'Individual entries', individual: true, rows: [rows[0], rows[1], rows[6]] },
  ]);
});

test('frequency wins over fallback categories and archived entries never get a key', () => {
  const catalog = ['Accommodation', 'Books', 'Groceries', 'Hidden', 'Transport', 'Zoning'].map(
    (name) => ({ name, id: name, color: 'sage' as const, archived: name === 'Hidden' }),
  );
  assert.deepEqual(rankCategories(catalog, { Zoning: 10, Books: 3, Hidden: 14 }), [
    'Zoning',
    'Books',
    'Groceries',
    'Transport',
    'Accommodation',
  ]);
});
