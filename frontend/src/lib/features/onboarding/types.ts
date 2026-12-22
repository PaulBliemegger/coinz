import type { Palette } from '#lib/palette.ts';

export type OnboardingStatus = {
  step: 'appearance' | 'settings' | 'starters' | 'restored' | 'complete';
  deferred: boolean;
  palette: Palette | null;
  can_restore: boolean;
  has_classification_setup: boolean;
};

export type OnboardingAction =
  | { action: 'appearance'; palette: Palette }
  | { action: 'start_fresh' | 'finish' | 'defer' | 'resume' }
  | { action: 'apply_starters'; categories: string[]; labels: string[] };
