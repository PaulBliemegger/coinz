import { fromStore, writable } from 'svelte/store';
export const dates = ['DD.MM.YYYY', 'DD/MM/YYYY', 'MM/DD/YYYY', 'YYYY-MM-DD'] as const;
export const numbers = ['1,234.56', '1.234,56'] as const;
export const symbols = { EUR: '€', USD: '$', GBP: '£', CHF: 'CHF' } as const;
export type Currency = keyof typeof symbols;
export type DateFormat = (typeof dates)[number];

function preference<T extends string>(key: string, choices: readonly T[]) {
  let initial = choices[0];
  try {
    const saved = localStorage.getItem(key);
    initial = choices.find((value) => value === saved) ?? initial;
  } catch {
    /* Storage is optional. */
  }
  const store = writable(initial);
  const state = fromStore(store);
  return {
    get current() {
      return state.current;
    },
    select(value: string) {
      const choice = choices.find((item) => item === value);
      if (!choice) return;
      store.set(choice);
      try {
        localStorage.setItem(key, choice);
      } catch {
        /* Keep this tab usable. */
      }
    },
  };
}
export const dateFormat = preference('coinz.dateFormat', dates);
export const numberFormat = preference('coinz.numberFormat', numbers);
export const currency = fromStore(writable<Currency>('EUR'));
export function symbol() {
  return symbols[currency.current];
}

export function dateLabel(iso: string, format: DateFormat = dateFormat.current): string {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(iso)) return iso;
  const [year, month, day] = iso.split('-');
  return format.replace('YYYY', year).replace('MM', month).replace('DD', day);
}
function monthDays(year: number, month: number) {
  const leap = year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
  return [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
}
export function parseDate(input: string, format: DateFormat = dateFormat.current): string | null {
  const digits = input.replace(/[./-]/g, '');
  if (!/^\d{8}$/.test(digits)) return null;
  const parts =
    format === 'YYYY-MM-DD'
      ? [digits.slice(0, 4), digits.slice(4, 6), digits.slice(6)]
      : [digits.slice(4), digits.slice(2, 4), digits.slice(0, 2)];
  if (format === 'MM/DD/YYYY') [parts[1], parts[2]] = [parts[2], parts[1]];
  const [year, month, day] = parts.map(Number);
  const iso = parts.join('-');
  if (!year || !day || !month || month > 12 || day > monthDays(year, month)) return null;
  return input === digits || input === dateLabel(iso, format) ? iso : null;
}
export function stepDate(iso: string, step: 1 | -1) {
  let [year, month, day] = iso.split('-').map(Number);
  day += step;
  if (day === 0) {
    if (--month === 0) {
      year--;
      month = 12;
    }
    day = monthDays(year, month);
  } else if (day > monthDays(year, month)) {
    day = 1;
    if (++month === 13) {
      year++;
      month = 1;
    }
  }
  if (year < 1 || year > 9999) return iso;
  return [year, month, day].map((n, i) => String(n).padStart(i === 0 ? 4 : 2, '0')).join('-');
}
