import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { ImportRow } from '../src/lib/api.ts';
import { importPatterns } from '../src/lib/features/imports/patterns.ts';

const row = (record: number, description: string): ImportRow => ({
  record,
  description,
  date: '2026-11-01',
  amount_cents: '-100',
  external_id: '',
  error: null,
  status: 'new',
  candidates: [],
  duplicate_reasons: [],
});

test('uses the specific shared leading phrase and shows all selected literal matches', () => {
  const market = [
    row(2, 'Card payment Market North 201'),
    row(3, 'CARD PAYMENT Market North 202'),
    row(4, 'POS Card payment Market North'),
  ];
  const other = [row(5, 'Card payment Corner Café 123'), row(6, 'Card payment Corner Café 456')];
  assert.deepEqual(importPatterns([...market, ...other], {}), [
    { phrase: 'Card payment Market North', rows: market },
    { phrase: 'Card payment Corner Café', rows: other },
  ]);
});

test('skips a phrase that would touch classified or explicitly uncategorized rows', () => {
  const rows = [row(2, 'Market North 201'), row(3, 'Market North 202'), row(4, 'POS Market North')];
  assert.deepEqual(importPatterns(rows, { 4: { category_id: 'shopping', label_ids: [] } }), []);
  assert.deepEqual(
    importPatterns(rows, {
      4: { category_id: null, label_ids: [], category_confirmed: true },
    }),
    [],
  );
  assert.deepEqual(importPatterns([row(2, 'Market North'), row(3, 'MARKET NORTH')], {}), []);
});
