import type { Page } from '@playwright/test';

// Fixture mutations read the current ledger just as a newly opened editor would.
export async function revisionHeaders(page: Page, path: string): Promise<Record<string, string>> {
  if (!path.includes('/transactions/')) return {};
  const revisions: Record<string, number> = {};
  for (let index = 1; ; index++) {
    const { entries, pages } = await (
      await page.request.get(`/api/entries?page_size=100&page=${index}`)
    ).json();
    for (const entry of entries) revisions[entry.id] = entry.revision;
    if (index >= pages) break;
  }
  return { 'X-Coinz-Revisions': JSON.stringify(revisions) };
}
