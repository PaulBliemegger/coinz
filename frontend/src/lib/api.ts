import type { ImportRuleDraft, RuleSuggestions } from '#lib/features/rules/types.ts';
import type { ClassificationItem } from '#lib/features/classification/types.ts';
import { currency, type Currency } from './regional.ts';
export interface User {
  currency: Currency;
  currency_locked: boolean;
  id: string;
  username: string;
}
export interface Session {
  user: User | null;
  csrf_token: string;
}
export interface Source {
  id: string;
  name: string;
  latest_transaction_date: string | null;
}
export interface Transaction {
  advice?: { category_id: string | null; support: number; rules: string[]; conflict: boolean };
  revision: number;
  purchase_id: string | null;
  purchase_description?: string | null;
  is_transfer: boolean;
  category: ClassificationItem | null;
  labels: ClassificationItem[];
  id: string;
  source_id: string | null;
  source_name: string | null;
  date: string;
  description: string;
  amount_cents: string;
  origin: 'manual' | 'csv' | 'unknown';
  csv_linked: boolean;
}
export interface Summary {
  month: string;
  income_cents: string;
  spending_cents: string;
  net_cents: string;
  transaction_count: number;
}

export type ImportDuplicateReason =
  | { kind: 'same_file_fields' | 'same_file_id'; other_record: number }
  | {
      kind:
        | 'recorded_entry'
        | 'recorded_id_conflict'
        | 'same_file_entry_reference'
        | 'recorded_entry_reference_conflict'
        | 'recorded_file_row_conflict';
    };

export interface ImportRow {
  csv_category?: string;
  csv_category_id?: string;
  portable?: {
    category: string;
    labels: string[];
    source: string;
    entry_ref: string;
    source_ref: string;
    origin: string;
  };
  rule_suggestions?: RuleSuggestions;
  record: number;
  date: string;
  description: string;
  amount_cents: string;
  external_id: string;
  error: string | null;
  description_error?: string | null;
  status: 'new' | 'known' | 'review' | 'conflict' | 'invalid';
  more_candidates?: boolean;
  candidates: { id: string; date: string; description: string; amount_cents: string }[];
  duplicate_reasons: ImportDuplicateReason[];
}
export interface ImportOutcome {
  batch_id: string;
  added: number;
  matched: number;
  skipped: number;
  known: number;
  latest_month: string | null;
  excluded: number;
  income_cents: string;
  spending_cents: string;
  rule_drafts?: ImportRuleDraft[];
}

export interface Provenance {
  source_name: string;
  record_number: number;
  date: string;
  description: string;
  amount_cents: string;
}

let csrf = '';
export function ledgerQuery(month: string, sourceId: string): string {
  const query = new URLSearchParams({ month });
  if (sourceId) query.set('source_id', sourceId);
  return query.toString();
}

export function setCsrf(token: string) {
  csrf = token;
}

export class ApiError extends Error {
  constructor(
    message: string,
    public status: number,
  ) {
    super(message);
  }
}

async function request(
  path: string,
  method: string,
  body?: unknown,
  bound = true,
  entries?: Transaction[],
  submission?: string,
): Promise<Response> {
  const token = csrf;
  if (bound && !token) throw new ApiError('Please log in again.', 401);
  let response: Response;
  try {
    response = await fetch(`/api${path}`, {
      method,
      credentials: 'same-origin',
      headers: {
        ...(submission ? { 'Idempotency-Key': submission } : {}),
        ...(entries
          ? {
              'X-Coinz-Revisions': JSON.stringify(
                Object.fromEntries(entries.map(({ id, revision }) => [id, revision])),
              ),
            }
          : {}),
        ...(bound ? { 'X-Coinz-Session': token } : {}),
        ...(!['/session', '/login', '/logout'].includes(path)
          ? { 'X-Coinz-Currency': currency.current }
          : {}),
        ...(body !== undefined ? { 'Content-Type': 'application/json' } : {}),
        ...(method !== 'GET' ? { 'X-CSRF-Token': csrf } : {}),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw new ApiError('Could not reach coinz. Check the connection and try again.', 0);
  }
  if (bound && token !== csrf) throw new ApiError('Session changed.', 0);
  if (bound && response.status === 401) window.dispatchEvent(new Event('coinz-session-ended'));
  if (!response.ok) {
    const data = await response.json().catch(() => null);
    throw new ApiError(
      data?.error ?? 'The request could not be completed. Please try again.',
      response.status,
    );
  }
  return response;
}

export async function checkSession() {
  return (await request('/session', 'GET')).json() as Promise<Session>;
}

export async function downloadExport(filename: string) {
  const token = csrf;
  const response = await request(`/exports/${filename}`, 'GET');
  const blob = await response.blob();
  if (token !== csrf) return;
  const link = document.createElement('a');
  link.href = URL.createObjectURL(blob);
  link.download = `coinz-${filename}`;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 30000);
}

export async function recordTransaction(body: unknown, submission: string) {
  const response = await request('/transactions', 'POST', body, true, undefined, submission);
  await response.json();
}

export async function api<T>(
  path: string,
  method = 'GET',
  body?: unknown,
  entries?: Transaction[],
): Promise<T> {
  const response = await request(
    path,
    method,
    body,
    !['/session', '/login'].includes(path),
    entries,
  );
  if (response.status === 204) return undefined as T;
  return response.json() as Promise<T>;
}

export interface Totals {
  income_cents: string;
  spending_cents: string;
  net_cents: string;
  transaction_count: number;
}
export interface EntriesPage {
  category_frequency?: Record<string, number>;
  unsorted_count: number;
  entries: Transaction[];
  totals: Totals;
  page: number;
  pages: number;
  page_size: number;
}
export interface DashboardData {
  month: string;
  monthly: Totals;
  yearly: Totals;
  months: (Totals & { month: string })[];
  latest: Transaction[];
  latest_date: string | null;
  latest_import: string | null;
  spending_categories: CategorySpending[];
}
export interface CategorySpending {
  category: ClassificationItem | null;
  spending_cents: string;
  entry_count: number;
  share_percent: string | null;
}
export interface TrendMonth extends Totals {
  month: string;
  category_spending_cents: string;
  category_target_cents: string | null;
  category_entry_count: number;
}
export interface InsightTrends {
  category: ClassificationItem | null;
  months: TrendMonth[];
}
export interface ImportBatch {
  remaining: number;
  id: string;
  filename: string;
  source_name: string;
  created_at: string;
  start_date: string | null;
  end_date: string | null;
  added: number;
  matched: number;
  known: number;
  excluded: number;
  removed: number;
}
export interface ImportEntryPreview {
  receipt: boolean;
  id: string;
  date: string;
  description: string;
  amount_cents: string;
  overlapping: boolean;
}
export interface ImportReview {
  batch: ImportBatch;
  removable: number;
  edited: number;
  overlapping: number;
  already_deleted: number;
  removable_entries: ImportEntryPreview[];
  edited_entries: ImportEntryPreview[];
  token: string;
}
export interface ImportHistoryPage {
  batches: ImportBatch[];
  page: number;
  pages: number;
}

export interface ImportLayout {
  category?: string | null;
  date: string;
  amount: string;
  description: string;
  description_extra?: string[];
  external_id: string | null;
  delimiter: ',' | ';';
  date_format: 'YYYY-MM-DD' | 'DD.MM.YYYY' | 'DD/MM/YYYY';
  decimal: '.' | ',';
  grouping: '' | '.' | ',' | ' ';
}
export interface ImportProfile {
  id: string;
  name: string;
  revision: number;
  layout: ImportLayout;
}
export interface CsvSample {
  headers: string[];
  sample: string[][];
  total: number;
}
