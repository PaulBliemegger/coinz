/** Calendar boundaries stay local strings, including years 0001–0099 and 9999. */
export function spendingEntriesPath(
  month: string,
  categoryId?: string | null,
): `/entries?${string}` {
  return monthEntriesPath(month, 'spending', categoryId);
}

export function monthEntriesPath(
  month: string,
  entryType: 'spending' | 'income',
  categoryId?: string | null,
): `/entries?${string}` {
  const params = new URLSearchParams({
    start: `${month}-01`,
    end: monthEnd(month),
    entry_type: entryType,
  });
  if (categoryId === null) params.set('uncategorized', 'true');
  else if (categoryId !== undefined) params.set('category_ids', categoryId);
  return `/entries?${params}`;
}

export function monthEnd(month: string): string {
  const [year, monthNumber] = month.split('-').map(Number);
  const leap = year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
  const days = [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][monthNumber - 1];
  return `${month}-${days}`;
}

export function categoryChartColor(key: string, colorKeys: string[]): string {
  const index = Math.max(0, colorKeys.indexOf(key));
  return `hsl(${(index * 137.5 + 25) % 360} 30% 48%)`;
}

export type CategoryPreviewSource = 'pointer' | 'focus';
