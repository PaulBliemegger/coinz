function score(name: string, query: string) {
  if (name === query) return 0;
  if (name.startsWith(query)) return 1;
  if (name.split(/[^\p{L}\p{N}]+/u).some((word) => word.startsWith(query))) return 2;
  return name.includes(query) ? 3 : 4;
}

export function searchNames<T extends { name: string }>(items: T[], search: string): T[] {
  const query = search.trim().toLowerCase();
  if (!query) return items;
  return items
    .map((item) => ({ item, rank: score(item.name.toLowerCase(), query) }))
    .filter(({ rank }) => rank < 4)
    .sort((a, b) => a.rank - b.rank)
    .map(({ item }) => item);
}

export function moveHighlight(event: KeyboardEvent, length: number, index: number) {
  if (event.isComposing || !length || !['ArrowUp', 'ArrowDown'].includes(event.key)) return index;
  event.preventDefault();
  return (length + index + (event.key === 'ArrowDown' ? 1 : -1)) % length;
}
