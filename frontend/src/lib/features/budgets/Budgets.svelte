<script lang="ts">
  import { chooseMonth } from '../dashboard/month-navigation.ts';
  import { symbol } from '#lib/regional.ts';
  import DateField from '#lib/components/DateField.svelte';
  import { api, ApiError } from '#lib/api.ts';
  import { money, amountInput, localDate, monthLabel, dateLabel } from '#lib/money.ts';
  import { onMount, onDestroy, tick } from 'svelte';
  import { beforeNavigate } from '$app/navigation';
  import { resolve } from '$app/paths';
  import BudgetVariance from './BudgetVariance.svelte';
  import { nextIncomeKey, readBudgetDraft, retainBudgetDraft } from './draft.ts';
  import { adjacentMonth } from '../ledger/period.ts';
  import MonthPicker from '../dashboard/MonthPicker.svelte';
  import { budgetEntriesPath } from './entry-link.ts';
  import type { BudgetPlan, IncomeDraft } from './types.ts';

  let {
    owner,
    refresh,
    onunauthorized,
  }: { owner: string; refresh: number; onunauthorized: () => void } = $props();
  let month = $state(localDate().slice(0, 7));
  let asOf = $state(localDate());
  let plan = $state<BudgetPlan | null>(null);
  let savings = $state('0.00');
  let categories = $state<{ id: string; amount: string }[]>([]);
  let income = $state<IncomeDraft[]>([]);
  let loading = $state(true);
  let saving = $state(false);
  let dirty = $state(false);
  let editingIncome = $state(false);
  let editingSavings = $state(false);
  let editingCategories = $state(false);
  let editing = $derived(editingIncome || editingSavings || editingCategories);
  function openEditors() {
    editingIncome = true;
    editingSavings = editingCategories = true;
  }
  function closeEditors() {
    editingIncome = false;
    editingSavings = editingCategories = false;
  }
  let initialized = $state(false);
  let revision = 0;

  let error = $state('');
  let saveError = $state('');
  let notice = $state('');
  let retry = $state(0);
  let copyMonth = $state('');
  let copyNotice = $state('');
  let awaitingRestore = $derived(
    plan?.income.some((item) => item.unrestored_receipt_count > 0) ?? false,
  );
  let receiptsById = $derived(new Map(plan?.receipts.map((receipt) => [receipt.id, receipt])));
  let discardDialog: HTMLDialogElement;
  let discardAction = $state('');
  let discard: (() => void) | null = null;
  let formError = $state<HTMLParagraphElement>();

  onMount(() => {
    const retained = readBudgetDraft(owner);
    const requested = new URLSearchParams(window.location.search).get('month');
    if (retained) {
      month = chooseMonth(retained.month);
      asOf = retained.asOf;
      revision = retained.revision;
      savings = retained.savings;
      categories = retained.categories;
      income = retained.income;
      dirty = true;
      openEditors();

      notice = `Resumed your unsaved ${monthLabel(month)} plan.`;
    } else if (requested && /^(?!0000)\d{4}-(0[1-9]|1[0-2])$/.test(requested)) {
      month = requested;
    }
    initialized = true;
  });
  onDestroy(() => {
    retainBudgetDraft(
      owner,
      dirty
        ? {
            month,
            asOf,
            revision,
            savings,
            categories: $state.snapshot(categories),
            income: $state.snapshot(income),
          }
        : null,
    );
  });

  beforeNavigate(({ cancel, willUnload }) => {
    if (saving || (dirty && willUnload)) {
      cancel();
    }
  });

  function confirmDiscard(action: string, proceed: () => void) {
    if (!dirty) {
      proceed();
      return;
    }
    discard = proceed;
    discardAction = action;
    discardDialog.showModal();
  }
  function message(cause: unknown) {
    if (cause instanceof ApiError && cause.status === 401) onunauthorized();
    return cause instanceof Error ? cause.message : 'Could not update the budget.';
  }
  function draft(next: BudgetPlan, copying = false) {
    savings = amountInput(next.savings_cents);
    categories = (
      copying ? next.categories.filter((c) => !c.category.archived) : next.categories
    ).map((c) => ({
      id: c.category.id,
      amount: c.budget_cents === null ? '' : amountInput(c.budget_cents),
    }));
    income = next.income.map((i) => ({
      key: nextIncomeKey(),
      id: copying ? null : i.id,
      name: i.name,
      amount: amountInput(i.planned_cents),
      complete: copying ? false : i.complete,
      transaction_ids: copying ? [] : [...i.transaction_ids],
    }));
    dirty = copying;
    if (!copying) revision = next.revision;
  }
  function cancelDraft() {
    const saved = plan;
    if (!saved) return;
    confirmDiscard('restore the saved plan', () => {
      draft(saved);
      saveError = '';
      copyNotice = '';
      notice = 'Changes discarded.';
      closeEditors();
      retainBudgetDraft(owner, null);
    });
  }
  $effect(() => {
    if (!initialized) return;
    const selected = month;
    const through = asOf;
    void retry;
    void refresh;
    let active = true;
    loading = true;
    error = '';
    saveError = '';
    api<BudgetPlan>(`/budgets/${selected}?as_of=${through}`)
      .then((next) => {
        if (active) {
          plan = next;
          if (dirty) {
            if (next.revision !== revision)
              notice =
                'The saved plan changed. Your unsaved draft is still here. Cancel the draft to see the saved plan.';
            const existing = new Set(categories.map((row) => row.id));
            for (const row of next.categories) {
              if (!existing.has(row.category.id))
                categories.push({
                  id: row.category.id,
                  amount: row.budget_cents === null ? '' : amountInput(row.budget_cents),
                });
            }
          } else {
            draft(next);
            closeEditors();
          }
          copyMonth = adjacentMonth(selected, -1) ?? selected;
        }
      })
      .catch((cause) => {
        if (active) error = message(cause);
      })
      .finally(() => {
        if (active) loading = false;
      });
    return () => {
      active = false;
    };
  });
  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!plan || saving || !dirty || awaitingRestore) return;
    saving = true;
    saveError = '';
    notice = '';
    try {
      await api(`/budgets/${month}`, 'PUT', {
        revision,
        savings: savings || '0',
        categories: categories
          .filter((c) => c.amount.trim() !== '')
          .map((c) => ({ category_id: c.id, amount: c.amount })),
        income: income.map(({ id, name, amount, complete, transaction_ids }) => ({
          id,
          name,
          amount,
          complete,
          transaction_ids,
        })),
      });
      dirty = false;
      closeEditors();
      retainBudgetDraft(owner, null);
      notice = 'Budget saved.';
      copyNotice = '';
      retry++;
    } catch (cause) {
      saveError = message(cause);
      await tick();
      formError?.focus();
    } finally {
      saving = false;
    }
  }
  async function copy() {
    if (!copyMonth || copyMonth === month || saving) return;
    saving = true;
    saveError = '';
    notice = '';
    try {
      const source = await api<BudgetPlan>(`/budgets/${copyMonth}?as_of=${asOf}`);
      if (!source.revision) throw new Error('There is no saved plan in that month.');
      draft(source, true);
      openEditors();
      const skippedTargets = source.categories.some(
        (row) => row.category.archived && row.budget_cents !== null,
      );
      copyNotice = `Copied ${monthLabel(copyMonth)} into this draft. Receipt links and completion status start fresh.${skippedTargets ? ' Archived category targets were skipped.' : ''} Save to apply.`;
    } catch (cause) {
      saveError = message(cause);
      await tick();
      formError?.focus();
    } finally {
      saving = false;
    }
  }
  function receiptUsed(id: string, key: string) {
    return income.some((i) => i.key !== key && i.transaction_ids.includes(id));
  }
</script>

<fieldset class="budget-period" disabled={saving}>
  <MonthPicker
    value={month}
    context="Budget"
    onchange={(value) => {
      if (month === value) return;
      confirmDiscard('switch months', () => {
        dirty = false;
        closeEditors();
        retainBudgetDraft(owner, null);
        month = chooseMonth(value);
        notice = '';
        copyNotice = '';
        copyMonth = '';
      });
    }}
  />
  <DateField
    label="Recorded through"
    required
    value={asOf}
    onchange={(value) => {
      if (!value || value === asOf) return;
      confirmDiscard('change the recorded-through date', () => {
        dirty = false;
        closeEditors();
        retainBudgetDraft(owner, null);
        asOf = value;
        notice = '';
        copyNotice = '';
      });
    }}
  />
</fieldset>
{#if notice}<p role="status" class="notice">{notice}</p>{/if}
{#if error}<p class="error" role="alert">
    {error} <button class="button" onclick={() => retry++}>Reload budget</button>
  </p>
{:else if loading}<p role="status">Gathering this month's plan…</p>
{:else if plan}
  {#if awaitingRestore}
    <p class="notice" role="status">
      Some saved income receipts are waiting for their entries. Restore your CSV to finish linking
      them and resume editing.
      {#if dirty}<button class="button" onclick={cancelDraft}>Cancel draft</button>{/if}
    </p>
  {/if}
  {#snippet actions()}
    <div class="plan-actions">
      {#if editing}
        <button type="button" class="button" onclick={cancelDraft}>Cancel</button>
        <button class="button primary" disabled={!dirty}>
          {saving ? 'Working…' : 'Save plan'}
        </button>
      {/if}
    </div>
  {/snippet}
  <form onsubmit={save}>
    <fieldset disabled={saving || awaitingRestore} class="budget-form">
      <div class="plan-bar">
        <div>
          <h2>{monthLabel(month)} plan</h2>
          <p role="status" class:unsaved={dirty} class="plan-status">
            {dirty
              ? 'Unsaved changes'
              : editing
                ? 'Editing saved plan'
                : plan.revision
                  ? 'Saved plan'
                  : 'No saved plan yet'}
          </p>
        </div>
        {@render actions()}
      </div>
      <div class="plan-comparison" role="region" aria-label="Monthly allocation">
        <div class="allocation-total">
          {#if plan.unallocated_cents.startsWith('-')}
            <strong>
              {money(plan.unallocated_cents.slice(1))} more allocated than expected income
            </strong>
          {:else if !plan.income.length}<strong>Expected income not set</strong>
          {:else}<strong>{money(plan.unallocated_cents)} left to allocate</strong>{/if}
        </div>
        <dl>
          <div>
            <dt>Expected income</dt>
            <dd>{money(plan.planned_income_cents)}</dd>
          </div>
          <div>
            <dt>Savings</dt>
            <dd>{money(plan.savings_cents)}</dd>
          </div>
          <div>
            <dt>Category targets</dt>
            <dd>{money(plan.budget_total_cents)}</dd>
          </div>
        </dl>
        <small>
          {plan.revision ? 'Saved plan' : 'No saved plan'}{dirty
            ? ' · Draft changes excluded until saved'
            : ''} · Recorded through {dateLabel(asOf)}
        </small>
      </div>
      {#if editing}
        <details class="copy-plan">
          <summary>Copy another month's plan</summary>
          <div class="budget-toolbar">
            <MonthPicker
              value={copyMonth || month}
              context="Copy from"
              onchange={(value) => (copyMonth = value)}
            />
            <button
              type="button"
              class="button"
              disabled={!copyMonth || copyMonth === month}
              onclick={() => confirmDiscard('copy the selected plan', copy)}
            >
              Copy plan
            </button>
          </div>
          <p class="muted">
            Copy {monthLabel(copyMonth || month)} into {monthLabel(month)}, then save to apply.
          </p>
        </details>
      {/if}
      {#if copyNotice}<p role="status">{copyNotice}</p>{/if}
      {#if saveError}<p class="error" role="alert" tabindex="-1" bind:this={formError}>
          {saveError}
        </p>
        <button
          type="button"
          class="button"
          onclick={() =>
            confirmDiscard('reload the saved plan', () => {
              dirty = false;
              retry++;
            })}
        >
          Reload saved plan
        </button>{/if}
      <section aria-labelledby="budget-income-heading">
        <div class="section-heading">
          <h2 id="budget-income-heading">Expected income</h2>
          {#if !editingIncome}<button
              type="button"
              class="button"
              onclick={() => (editingIncome = true)}
            >
              Edit income
            </button>{/if}
          {#if editingIncome || !income.length}<button
              type="button"
              class="button"
              disabled={income.length >= 100}
              aria-label="Add expected income"
              onclick={async () => {
                editingIncome = true;
                const key = nextIncomeKey();
                income = [
                  ...income,
                  {
                    key,
                    id: null,
                    name: '',
                    amount: '',
                    complete: false,
                    transaction_ids: [],
                  },
                ];
                dirty = true;
                await tick();
                document.getElementById(`income-name-${key}`)?.focus();
              }}
            >
              Add income
            </button>{/if}
        </div>
        {#each income as item (item.key)}
          {@const saved = plan.income.find((i) => i.id === item.id)}
          <div class="expected-income-item">
            <div class="budget-toolbar">
              {#if editingIncome}<label>
                  Income name<input
                    id={`income-name-${item.key}`}
                    required
                    maxlength="100"
                    bind:value={item.name}
                    oninput={() => (dirty = true)}
                  />
                </label>
                <label>
                  Expected amount ({symbol()})<input
                    required
                    inputmode="decimal"
                    bind:value={item.amount}
                    oninput={() => (dirty = true)}
                  />
                </label>
                <button
                  type="button"
                  class="button quiet"
                  aria-label={`Remove expected income ${item.name || 'new item'}`}
                  onclick={() => {
                    income = income.filter((i) => i.key !== item.key);
                    dirty = true;
                  }}
                >
                  Remove
                </button>
              {:else}
                <strong>{item.name}</strong><span>
                  {money(saved?.planned_cents ?? '0')} expected
                </span>
              {/if}
            </div>
            {#if saved}
              <p class="receipt-totals">
                <strong>{money(saved.received_cents)} received</strong> · {money(
                  saved.pending_cents,
                )}
                still expected{dirty ? ' in saved plan' : ''}
              </p>
            {/if}
            {#if item.transaction_ids.length}
              <ul class="linked-receipts" aria-label="Linked receipts">
                {#each item.transaction_ids as id (id)}
                  {@const receipt = receiptsById.get(id)}
                  <li>
                    {#if receipt}
                      <span>
                        <strong>{receipt.description}</strong><small>
                          {dateLabel(receipt.date)} · {money(receipt.amount_cents)}
                        </small>
                      </span>
                    {:else}
                      <span>Receipt unavailable through {dateLabel(asOf)}</span>
                    {/if}
                    {#if editingIncome || !income.length}<button
                        type="button"
                        class="button quiet"
                        aria-label={receipt
                          ? `Unlink ${receipt.description}`
                          : 'Unlink unavailable receipt'}
                        onclick={() => {
                          item.transaction_ids = item.transaction_ids.filter(
                            (linked) => linked !== id,
                          );
                          dirty = true;
                        }}
                      >
                        Unlink
                      </button>{/if}
                  </li>
                {/each}
              </ul>
              {#if saved?.invalid_receipt_count && item.transaction_ids.some((id) => !receiptsById.has(id))}
                <p class="error">
                  A linked entry changed. Unlink entries that are no longer income in this month
                  before saving. Later receipts can be reviewed by changing Recorded through.
                </p>
              {/if}
            {/if}
            {#if editingIncome}<label class="setup-choice">
                <input
                  type="checkbox"
                  bind:checked={item.complete}
                  onchange={() => (dirty = true)}
                />Nothing more expected for this item
              </label>
              <details>
                <summary>Choose recorded income ({item.transaction_ids.length} linked)</summary>
                <div class="budget-receipts">
                  {#each plan.receipts as receipt (receipt.id)}<label class="setup-choice">
                      <input
                        type="checkbox"
                        value={receipt.id}
                        bind:group={item.transaction_ids}
                        disabled={receiptUsed(receipt.id, item.key)}
                        onchange={() => (dirty = true)}
                      />{dateLabel(receipt.date)} · {receipt.description} · {money(
                        receipt.amount_cents,
                      )}
                    </label>{:else}<p class="muted">
                      No recorded income in this month through the selected date.
                    </p>{/each}
                </div>
              </details>
            {:else if item.complete}<p class="muted">Nothing more expected</p>{/if}
          </div>
        {:else}<p class="muted">
            Add salary, freelance work or other income you expect. Recorded income always counts
            once, even when it has no expected item.
          </p>{/each}
      </section>
      <section aria-labelledby="budget-savings-heading" class="savings-section">
        <div class="section-heading">
          <h2 id="budget-savings-heading">Set aside for savings</h2>
          {#if !editingSavings}<button
              type="button"
              class="button"
              onclick={() => (editingSavings = true)}
            >
              Edit savings
            </button>{/if}
        </div>
        <p class="muted">
          Reserve part of this month's income before allocating spending targets. Moving money
          between your own accounts is a transfer.
        </p>
        {#if editingSavings}
          <label class="savings-input">
            Savings amount ({symbol()})<input
              inputmode="decimal"
              bind:value={savings}
              oninput={() => (dirty = true)}
            />
          </label>
        {:else}<strong>{money(plan.savings_cents)} reserved</strong>{/if}
      </section>
      <section aria-labelledby="budget-categories-heading">
        <div class="section-heading">
          <h2 id="budget-categories-heading">Category targets</h2>
          {#if !editingCategories}<button
              type="button"
              class="button"
              onclick={() => (editingCategories = true)}
            >
              Edit categories
            </button>{/if}
        </div>
        <p class="muted">
          Leave a target blank to leave it unset. Enter {symbol()}0 to set a zero budget. Spending
          without a target still reduces spending room ({money(plan.unbudgeted_spending_cents)} recorded).
        </p>
        <div class="budget-category-list">
          {#each plan.categories.filter((c) => !c.category.archived || c.budget_cents !== null || c.spending_cents !== '0') as row (row.category.id)}
            {@const entry = categories.find((c) => c.id === row.category.id)}
            {#if entry}<div class="budget-category-row">
                <strong>{row.category.name}{row.category.archived ? ' · Archived' : ''}</strong>
                <div>
                  {#if editingCategories}
                    <label>
                      Target ({symbol()})<input
                        aria-label={`${row.category.name} budget (${symbol()})`}
                        inputmode="decimal"
                        placeholder="Not set"
                        bind:value={entry.amount}
                        oninput={() => (dirty = true)}
                      />
                    </label>
                  {:else}
                    <small>Target</small>{row.budget_cents === null
                      ? 'Not set'
                      : money(row.budget_cents)}
                  {/if}
                </div>
                <span>
                  <small>Recorded expenses</small>
                  {#if budgetEntriesPath(month, row.category.id, asOf)}<a
                      href={resolve(budgetEntriesPath(month, row.category.id, asOf)!)}
                      aria-label={`View recorded expenses for ${row.category.name}: ${money(row.spending_cents)}`}
                    >
                      {money(row.spending_cents)}
                    </a>{:else}{money(row.spending_cents)}{/if}
                </span>
                <span>
                  <small>{dirty ? 'Difference on saved plan' : 'Difference'}</small>
                  {#if row.remaining_cents !== null}<BudgetVariance
                      remaining={row.remaining_cents}
                      {month}
                    />{:else}No target{/if}
                </span>
              </div>{/if}
          {/each}
        </div>
      </section>
      <div class="plan-comparison">
        <h2>Recorded through {dateLabel(asOf)}</h2>
        <div class="budget-cards" aria-label="Income after spending and savings">
          <div>
            <span>After recorded spending and savings</span><strong>
              {money(plan.from_recorded_cents)}
            </strong>
          </div>
          <div>
            <span>Including income still expected</span><strong>
              {money(plan.including_pending_cents)}
            </strong>
          </div>
        </div>
        <p class="muted">
          Recorded income {money(plan.recorded_income_cents)}
          − recorded spending {money(plan.spending_cents)} − savings {money(plan.savings_cents)}.
          Pending income adds {money(plan.pending_income_cents)} to the second figure.
        </p>

        <div class="saved-summary" aria-label="Saved budget summary">
          <div>
            <small>Spending in budgeted categories</small>
            {#if plan.categories.some((row) => row.budget_cents !== null)}
              <BudgetVariance remaining={plan.budget_remaining_cents} {month} />
              <span>
                {money(plan.targeted_spending_cents)} recorded · {money(plan.budget_total_cents)} target
              </span>
            {:else}<strong>No targets set</strong>{/if}
          </div>
          <div>
            <small>Spending without a target</small><strong>
              {money(plan.unbudgeted_spending_cents)}
            </strong>
          </div>
        </div>
        {#if dirty}<p class="muted">Save your changes to update these comparisons.</p>{/if}
      </div>
      {#if editing}{@render actions()}{/if}
    </fieldset>
  </form>
{/if}

<dialog bind:this={discardDialog} aria-labelledby="discard-plan-heading">
  <h2 id="discard-plan-heading">Discard unsaved changes?</h2>
  <p>Discard your changes to the {monthLabel(month)} plan to {discardAction}.</p>
  <form
    method="dialog"
    class="plan-actions"
    onsubmit={(event) => {
      event.preventDefault();
      const confirmed = (event.submitter as HTMLButtonElement).value === 'discard';
      discardDialog.close();
      if (confirmed) discard?.();
      discard = null;
    }}
  >
    <button class="button" value="keep">Keep editing</button>
    <button class="button destructive" value="discard">Discard changes</button>
  </form>
</dialog>

<style>
  dialog {
    width: min(28rem, calc(100% - 2rem));
  }
  .budget-period,
  .budget-form {
    border: 0;
    padding: 0;
    margin: 0;
    min-width: 0;
  }
  .budget-period,
  .plan-bar,
  .plan-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.6rem 1rem;
  }
  .plan-bar {
    justify-content: space-between;
    padding: 1rem;
    background: var(--soft);
    border-radius: 0.65rem;
  }
  .plan-status {
    color: var(--muted);
    margin: 0;
  }
  .unsaved {
    color: var(--review-ink);
    font-weight: 600;
  }
  .copy-plan summary,
  .expected-income-item summary {
    cursor: pointer;
    min-height: 44px;
    align-content: center;
  }
  .linked-receipts {
    list-style: none;
    padding: 0;
  }
  .linked-receipts li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    border-bottom: 1px solid var(--line);
  }
  .linked-receipts span {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .linked-receipts small {
    display: block;
    font-size: 0.875rem;
    color: var(--muted);
  }
  .receipt-totals {
    color: var(--muted);
  }
  .budget-period {
    justify-content: space-between;
    margin-block: 1rem;
  }
  .budget-period :global(.overview-picker) {
    margin: 0;
  }
  .savings-input {
    max-width: 20rem;
    margin: 1rem 0;
  }
  .saved-summary {
    background: var(--paper);
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 12rem), 1fr));
    gap: 1rem;
    margin-top: 1rem;
    padding: 1rem;
    border: 1px solid var(--line);
    border-radius: 0.65rem;
  }
  .saved-summary small,
  .saved-summary span {
    display: block;
    font-size: 0.875rem;
    color: var(--muted);
  }
  .saved-summary strong,
  .saved-summary :global(strong) {
    display: block;
    font-size: 1.3rem;
  }
  .budget-form > section,
  .plan-comparison {
    background: var(--paper);
    padding: 1rem;
    border: 1px solid var(--line);
    border-radius: 0.65rem;
  }
  .budget-form .section-heading {
    flex-wrap: wrap;
    gap: 0.45rem;
  }
  .plan-comparison dl {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 10rem), 1fr));
    gap: 0.35rem 1rem;
    margin: 0.75rem 0;
  }
  .plan-comparison dt,
  .plan-comparison small {
    color: var(--muted);
    font-size: 0.875rem;
  }
  .plan-comparison dd {
    margin: 0;
    font-weight: 650;
    overflow-wrap: anywhere;
  }
  @media (max-width: 620px) {
    .plan-comparison dl {
      grid-template-columns: 1fr;
    }
    .plan-comparison dl div {
      display: flex;
      justify-content: space-between;
      gap: 0.45rem;
      flex-wrap: wrap;
    }
  }
  .copy-plan :global(.overview-picker) {
    margin: 0;
  }
  .allocation-total {
    font-size: 1.2rem;
  }
  .budget-cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 230px), 1fr));
    gap: 1rem;
    margin: 1.5rem 0;
  }
  .budget-cards > div {
    padding: 1rem;
    background: var(--soft);
    border-radius: 0.65rem;
  }
  .budget-cards span,
  .budget-cards strong {
    display: block;
  }
  .budget-cards strong {
    font-size: 1.7rem;
    font-weight: 500;
    overflow-wrap: anywhere;
  }
  .budget-toolbar {
    display: flex;
    align-items: end;
    flex-wrap: wrap;
    gap: 0.75rem;
    margin: 1rem 0;
  }
  .budget-toolbar label {
    flex: 1 1 180px;
    min-width: 0;
    max-width: 25rem;
  }
  section {
    margin: 2rem 0;
  }
  .expected-income-item {
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 0.6rem;
    padding: 1rem;
    margin: 0.75rem 0;
  }
  .budget-receipts {
    max-height: 16rem;
    overflow-y: auto;
  }
  .budget-category-list {
    margin-top: 0.75rem;
    padding-inline: 1rem;
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 0.65rem;
  }
  .budget-category-list:empty {
    display: none;
  }
  .budget-category-row {
    display: grid;
    grid-template-columns: minmax(0, 1.2fr) minmax(7rem, 1fr) repeat(2, minmax(0, 1fr));
    align-items: center;
    gap: 1rem;
    padding: 0.85rem 0;
    border-bottom: 1px solid var(--line);
  }
  .budget-category-row:last-child {
    border-bottom: 0;
  }
  .budget-category-row small {
    display: block;
    font-size: 0.875rem;
    color: var(--muted);
  }
  .budget-category-row strong {
    overflow-wrap: anywhere;
  }
  .budget-category-row a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    color: var(--accent);
  }
  @media (max-width: 620px) {
    .budget-category-row {
      grid-template-columns: 1fr 1fr;
      gap: 0.75rem;
    }
    .budget-category-row > strong {
      grid-column: 1 / -1;
    }
  }
</style>
