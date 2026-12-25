import { resolve } from '$app/paths';
import { replaceState } from '$app/navigation';
import { page } from '$app/state';

export function reportMonth(url: URL) {
  const value = url.searchParams.get('month') ?? url.searchParams.get('start')?.slice(0, 7);
  return value && /^(?!0000)\d{4}-(0[1-9]|1[0-2])$/.test(value) ? value : null;
}

// A report picker changes the current history entry so Back restores its month.
export function chooseMonth(value: string) {
  const url = new URL(page.url.href);
  url.searchParams.set('month', value);
  const path = url.pathname.endsWith('/budgets')
    ? '/budgets'
    : url.pathname.endsWith('/insights')
      ? '/insights'
      : '/';
  replaceState(resolve(`${path}?${url.searchParams}`), page.state);
  return value;
}
