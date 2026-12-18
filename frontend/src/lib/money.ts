import { currency, numberFormat, symbol } from './regional.ts';
export { dateLabel } from './regional.ts';
const grouped = new Intl.NumberFormat('en-US');
function decimal() {
  return numberFormat.current === '1.234,56' ? ',' : '.';
}
/** Cents travel as decimal strings; BigInt preserves every cent of an i64. */
export function money(value: string, showPlus = false): string {
  const cents = BigInt(value);
  const absolute = cents < 0n ? -cents : cents;
  const fraction = (absolute % 100n).toString().padStart(2, '0');
  const whole = grouped.format(absolute / 100n).replaceAll(',', decimal() === '.' ? ',' : '.');
  const formatted =
    symbol() + (currency.current === 'CHF' ? ' ' : '') + whole + decimal() + fraction;
  return `${cents < 0n ? '−' : showPlus && cents > 0n ? '+' : ''}${formatted}`;
}

export function amountInput(value: string): string {
  const cents = BigInt(value);
  const absolute = cents < 0n ? -cents : cents;
  return `${absolute / 100n}${decimal()}${(absolute % 100n).toString().padStart(2, '0')}`;
}

export function localDate(now = new Date()): string {
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
}

export function monthLabel(month: string): string {
  return new Intl.DateTimeFormat('en-GB', { month: 'long', year: 'numeric' }).format(
    new Date(`${month}-01T12:00:00`),
  );
}
