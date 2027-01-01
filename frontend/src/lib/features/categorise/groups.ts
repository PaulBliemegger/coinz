import { sharedPatterns } from '../imports/patterns.ts';

export type ReviewPosition = { index: number; members: string[]; individual: boolean };

const generic = /^(card|credit|debit|eur|payment|pos|purchase|sepa|transaction|transfer|visa)$/iu;
export function meaningful(description: string) {
  return description
    .split(/[^\p{L}\p{N}]+/u)
    .some((word) => !generic.test(word) && /\p{L}.*\p{L}/u.test(word));
}

export function reviewGroups<T extends { description: string; source_id: string | null }>(
  entries: T[],
) {
  const sources = new Map<string | null, T[]>();
  for (const entry of entries) {
    const group = sources.get(entry.source_id) ?? [];
    group.push(entry);
    sources.set(entry.source_id, group);
  }
  const groups: { phrase: string; rows: T[]; individual?: boolean }[] = [];
  const singles: T[] = [];
  for (const items of sources.values()) {
    const used = new Set<T>();
    const patterns = sharedPatterns(
      items.map((entry, record) => ({
        row: { record, description: entry.description, entry },
        description: entry.description.toLowerCase(),
        available: true,
      })),
    );
    for (const { phrase, rows } of patterns) {
      if (!meaningful(phrase)) continue;
      groups.push({ phrase, rows: rows.map((r) => r.entry) });
      for (const row of rows) used.add(row.entry);
    }
    const exact = new Map<string, T[]>();
    for (const entry of items) {
      if (used.has(entry)) continue;
      const key = entry.description.toLowerCase();
      const same = exact.get(key) ?? [];
      same.push(entry);
      exact.set(key, same);
    }
    for (const rows of exact.values()) {
      const phrase = rows[0].description;
      if (rows.length > 1 && meaningful(phrase)) groups.push({ phrase, rows });
      else singles.push(...rows);
    }
  }
  groups.sort((a, b) => b.rows.length - a.rows.length);
  if (singles.length)
    groups.push({ phrase: 'Individual entries', rows: singles, individual: true });
  return groups;
}
