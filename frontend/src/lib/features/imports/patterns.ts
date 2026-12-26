import type { ImportRow } from '#lib/api.ts';
import type { ImportClassificationDraft } from './classification.ts';

export interface ImportPattern {
  phrase: string;
  rows: ImportRow[];
}

export function importPatterns(
  additions: ImportRow[],
  classifications: Record<number, ImportClassificationDraft>,
): ImportPattern[] {
  const rows = additions.map((row) => {
    const draft = classifications[row.record];
    return {
      row,
      description: row.description.toLowerCase(),
      available:
        !draft?.category_id && !draft?.category_confirmed && !row.rule_suggestions?.conflict,
    };
  });

  return sharedPatterns(rows);
}

export function sharedPatterns<T extends { record: number; description: string }>(
  rows: { row: T; description: string; available: boolean }[],
): { phrase: string; rows: T[] }[] {
  // Gather phrases from the start of descriptions. Check the full literal match
  // set below, because the saved rule can also match in the middle of a description.
  const prefixes = new Map<
    string,
    { phrase: string; record: number; description: string; repeated: boolean }
  >();
  for (const { row, description, available } of rows) {
    if (!available) continue;
    const words = row.description.match(
      /^[\p{L}][\p{L}\p{M}\p{N}-]*(?:\s+[\p{L}][\p{L}\p{M}\p{N}-]*)*/u,
    )?.[0];
    if (!words) continue;
    for (const match of words.matchAll(/\s+|$/g)) {
      const phrase = words.slice(0, match.index);
      if (!/\s/.test(phrase)) continue;
      const key = phrase.toLowerCase();
      const previous = prefixes.get(key);
      if (!previous)
        prefixes.set(key, { phrase, record: row.record, description, repeated: false });
      else if (previous.description !== description) previous.repeated = true;
    }
  }

  const used = new Set<number>();
  const patterns: { phrase: string; rows: T[] }[] = [];
  const repeated = [...prefixes.entries()]
    .filter(([, prefix]) => prefix.repeated)
    .sort(([a], [b]) => b.length - a.length);
  for (const [prefix, { phrase, record }] of repeated) {
    if (used.has(record)) continue;
    const matches = rows.filter(({ description }) => description.includes(prefix));
    if (matches.some(({ row, available }) => !available || used.has(row.record))) continue;
    const group = matches.map(({ row }) => row);
    for (const row of group) used.add(row.record);
    patterns.push({ phrase, rows: group });
  }
  return patterns.sort((a, b) => b.rows.length - a.rows.length);
}
