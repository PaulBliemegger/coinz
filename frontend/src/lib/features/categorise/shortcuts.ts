import type { ClassificationItem } from '../classification/types.ts';

// Resolve ties using familiar starter names, then the catalog's stable ordering.
const starters = ['Groceries', 'Transport', 'Eating out', 'Housing', 'Household', 'Leisure'];
export function rankCategories(items: ClassificationItem[], frequency: Record<string, number>) {
  const priority = (name: string) => {
    const index = starters.indexOf(name);
    return index < 0 ? starters.length : index;
  };
  return items
    .filter((item) => !item.archived)
    .sort(
      (a, b) =>
        (frequency[b.id] ?? 0) - (frequency[a.id] ?? 0) || priority(a.name) - priority(b.name),
    )
    .map((item) => item.id);
}

export function readPins(owner: string): string[] {
  try {
    const ids: unknown = JSON.parse(localStorage.getItem('coinz.focus.' + owner) ?? '[]');
    return Array.isArray(ids)
      ? [...new Set(ids.filter((id) => typeof id === 'string'))].slice(0, 6)
      : [];
  } catch {
    return [];
  }
}
