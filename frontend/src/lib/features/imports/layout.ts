import type { ImportLayout } from '#lib/api.ts';

export function descriptionHeaders(layout: ImportLayout): string[] {
  return layout.description ? [layout.description, ...(layout.description_extra ?? [])] : [];
}
