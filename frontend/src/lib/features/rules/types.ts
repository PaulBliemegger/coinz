export type RuleOperator = 'contains' | 'contains_word' | 'equals';
export interface RuleDefinition {
  mark_transfer?: boolean;
  name: string;
  operator: RuleOperator;
  pattern: string;
  source_id: string | null;
  category_id: string | null;
  label_ids: string[];
  enabled: boolean;
  revision?: number;
}
export interface LabelRule extends RuleDefinition {
  id: string;
  revision: number;
  pause_reason: string | null;
}
export interface RuleSnapshot {
  revision: number;
  rules: LabelRule[];
}
export interface RuleSeed {
  mark_transfer?: boolean;
  description: string;
  operator?: RuleOperator;
  source_id?: string | null;
  category_id: string | null;
  label_ids: string[];
}
export interface RuleSuggestions {
  mark_transfer?: boolean;
  revision: number;
  category_id: string | null;
  category_candidates: string[];
  label_ids: string[];
  conflict: boolean;
  matched_rules: {
    mark_transfer?: boolean;
    id: string;
    name: string;
    operator: RuleOperator;
    pattern: string;
    category_id: string | null;
    label_ids: string[];
  }[];
}
export interface RuleExample {
  id: string;
  description: string;
  date: string;
  amount_cents: string;
}
export interface RuleMatchPreview {
  match_count: number;
  examples: RuleExample[];
  uncategorized_count: number;
  uncategorized_examples: RuleExample[];
}
export type RuleLink = Pick<LabelRule, 'id' | 'name'>;
export interface HistoryRuleSuggestion {
  pattern: string;
  operator: RuleOperator;
  source_id: null;
  category_id: string | null;
  uncategorized_count: number;
  match_count: number;
  examples: RuleExample[];
  covered_by: RuleLink | null;
  conflicting_rules: RuleLink[];
}
export interface ImportRuleDraft extends RuleSeed {
  source_id: string | null;
  entry_count: number;
  examples: RuleExample[];
}
export function importRuleDraftKey(draft: ImportRuleDraft): string {
  return `${draft.operator ?? 'equals'}:${draft.description}`;
}
export const operatorNames: Record<RuleOperator, string> = {
  contains: 'contains',
  contains_word: 'contains word',
  equals: 'equals',
};
