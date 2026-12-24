export const palettes = {
  sage: 'Sage / Chalk',
  slate: 'Slate / Mist',
  lavender: 'Lavender / Graphite',
  sand: 'Sand / Olive',
  clay: 'Clay / Mushroom',
} as const;

export type Palette = keyof typeof palettes;
export const defaultPalette: Palette = 'sage';
const paletteKey = 'coinz.palette';

export function parsePalette(value: unknown): Palette | null {
  return typeof value === 'string' && Object.hasOwn(palettes, value) ? (value as Palette) : null;
}

let sessionChoice: Palette | null = null;

export function loadPalette() {
  try {
    return {
      choice: sessionChoice ?? parsePalette(localStorage.getItem(paletteKey)),
      available: true,
    };
  } catch {
    return { choice: sessionChoice, available: false };
  }
}

export function applyPalette(value: Palette) {
  document.documentElement.dataset.palette = value;
}

export function savePalette(value: Palette) {
  applyPalette(value);
  try {
    localStorage.setItem(paletteKey, value);
    sessionChoice = null;
  } catch {
    sessionChoice = value;
  }
}
