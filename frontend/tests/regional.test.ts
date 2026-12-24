import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  currency,
  dates,
  numberFormat,
  dateLabel,
  parseDate,
  stepDate,
} from '../src/lib/regional.ts';
import { money, amountInput } from '../src/lib/money.ts';

test('date order is explicit and independent of browser locale', () => {
  const examples = ['29.02.2024', '29/02/2024', '02/29/2024', '2024-02-29'];
  for (const [index, format] of dates.entries()) {
    const text = examples[index];
    assert.equal(dateLabel('2024-02-29', format), text);
    assert.equal(parseDate(text, format), '2024-02-29');
    assert.equal(parseDate(text.replace(/\D/g, ''), format), '2024-02-29');
  }
  assert.equal(parseDate('04/03/2026', 'MM/DD/YYYY'), '2026-04-03');
  assert.equal(parseDate('04/03/2026', 'DD/MM/YYYY'), '2026-03-04');
  for (const date of [
    '29.02.1900',
    '31.04.2026',
    '12.13.2026',
    '00.01.2000',
    '01.01.0000',
    '1.2.2026',
    '03/04/2026',
    '',
  ]) {
    assert.equal(parseDate(date, 'DD.MM.YYYY'), null, date);
  }
  assert.equal(stepDate('2000-03-01', -1), '2000-02-29');
  assert.equal(stepDate('2026-12-31', 1), '2027-01-01');
  assert.equal(stepDate('0001-01-01', -1), '0001-01-01');
  assert.equal(stepDate('9999-12-31', 1), '9999-12-31');
});

test('formats signed cents in the selected unit without changing precision', () => {
  numberFormat.select('1.234,56');
  currency.current = 'USD';
  assert.equal(money('-9223372036854775808'), '−$92.233.720.368.547.758,08');
  assert.equal(amountInput('9223372036854775807'), '92233720368547758,07');
  currency.current = 'CHF';
  assert.equal(money('123456', true), '+CHF 1.234,56');
  numberFormat.select('1,234.56');
  currency.current = 'GBP';
  assert.equal(money('-1'), '−£0.01');
});
