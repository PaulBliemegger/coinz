export function selectEntry(selected: string[], id: string, checked: boolean) {
  return checked
    ? [...new Set([...selected, id])].slice(0, 100)
    : selected.filter((item) => item !== id);
}
