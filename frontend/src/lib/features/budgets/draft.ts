import type { IncomeDraft } from './types.ts';

export interface MonthlyDraft {
  month: string;
  asOf: string;
  revision: number;
  savings: string;
  categories: { id: string; amount: string }[];
  income: IncomeDraft[];
}

let owner: string | null = null;
let retained: MonthlyDraft | null = null;

export function setBudgetDraftOwner(id: string | null) {
  if (owner !== id) retained = null;
  owner = id;
}

export function readBudgetDraft(id: string): MonthlyDraft | null {
  return owner === id && retained ? structuredClone(retained) : null;
}

export function retainBudgetDraft(id: string, draft: MonthlyDraft | null) {
  if (owner === id) retained = draft;
}

// Keys survive a retained draft but never leave this tab or identify saved records.
let incomeSequence = 0;
export function nextIncomeKey() {
  return String(++incomeSequence);
}
