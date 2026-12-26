<script lang="ts">
  import { copy, tagline } from '#lib/voice.ts';
  import { currency, dates, dateFormat, numbers, numberFormat } from './regional.ts';
  import CurrencyChoice from './components/CurrencyChoice.svelte';
  import { onMount, tick } from 'svelte';
  import PaletteSelect from '#lib/features/settings/PaletteSelect.svelte';
  import CoinMark from '#lib/components/CoinMark.svelte';
  import {
    applyPalette,
    defaultPalette,
    loadPalette,
    savePalette,
    type Palette,
  } from '#lib/palette.ts';
  import AccountBackup from '#lib/features/settings/AccountBackup.svelte';
  import SettingsPortability from '#lib/features/settings/SettingsPortability.svelte';
  import Onboarding from '#lib/features/onboarding/Onboarding.svelte';
  import type { OnboardingStatus } from '#lib/features/onboarding/types.ts';
  import '#lib/features/classification/classification.css';
  import '#lib/features/rules/rules.css';
  import RuleEditor from '#lib/features/rules/RuleEditor.svelte';
  import {
    importRuleDraftKey,
    type ImportRuleDraft,
    type RuleSeed,
  } from '#lib/features/rules/types.ts';
  import ClassificationManager from '#lib/features/classification/ClassificationManager.svelte';
  import type { ClassificationCatalog } from '#lib/features/classification/types.ts';
  import { goto, onNavigate, pushState } from '$app/navigation';
  import { page } from '$app/state';
  import { resolve } from '$app/paths';
  import {
    api,
    ApiError,
    checkSession,
    setCsrf,
    type Source,
    type Session,
    type User,
    type Transaction,
  } from '#lib/api.ts';
  import ImportRuleDrafts from '#lib/features/imports/ImportRuleDrafts.svelte';
  import ImportDialog from '#lib/features/imports/ImportDialog.svelte';
  import Queue from '#lib/features/categorise/Queue.svelte';
  import EntriesWorkspace from '#lib/features/ledger/EntriesWorkspace.svelte';
  import TransactionEditor from '#lib/features/ledger/TransactionEditor.svelte';
  import Dashboard from '#lib/features/dashboard/Dashboard.svelte';
  import Insights from '#lib/features/insights/Insights.svelte';
  import { setBudgetDraftOwner } from '#lib/features/budgets/draft.ts';
  import Budgets from '#lib/features/budgets/Budgets.svelte';
  import ImportHistory from '#lib/features/imports/ImportHistory.svelte';
  import {
    parseAppearance,
    setAppearance,
    appearanceKey,
    type Appearance,
  } from '#lib/appearance.ts';
  import { escapeToCancel } from '#lib/features/ledger/escape.ts';
  let {
    view,
  }: {
    view:
      | 'home'
      | 'insights'
      | 'budgets'
      | 'entries'
      | 'imports'
      | 'organize'
      | 'new-import'
      | 'categorise';
  } = $props();
  import { reportMonth } from './features/dashboard/month-navigation.ts';
  const selectedMonth = $derived(reportMonth(new URL(page.url.href)));
  const subtitle = $derived(view === 'new-import' || view === 'categorise' ? '' : tagline(view));
  let refresh = $state(0);
  const transactionView = $derived(view === 'entries' || view === 'imports' || view === 'organize');
  let importRemovalBusy = $state(false);

  let user = $state<User | null>(null);
  const welcome = $derived(user ? '' : tagline('login'));
  let ready = $state(false);
  let busy = $state(false);
  let loading = $state(false);
  let checkingOnboarding = $state(false);
  let onboarding = $state<OnboardingStatus | null>(null);
  let onboardingError = $state('');
  const onboardingOpen = $derived(
    onboarding !== null && onboarding.step !== 'complete' && !onboarding.deferred,
  );
  let error = $state('');
  let notice = $state('');
  let saveAnimation = $state(0);
  let importReceipt = $state('');
  let importedBatch = $state('');
  let importRuleDrafts = $state<ImportRuleDraft[]>([]);
  let editingImportDraft = $state<string | null>(null);
  let importRuleStatus = $state('');
  let importStatusElement = $state<HTMLElement>();
  let importReceiptHeading = $state<HTMLHeadingElement>();

  function resetImportReceipt() {
    importReceipt = '';
    importRuleDrafts = [];
    importRuleStatus = '';
    editingImportDraft = null;
  }

  async function removeImportDraft(key: string, saved: boolean) {
    importRuleDrafts = importRuleDrafts.filter((draft) => importRuleDraftKey(draft) !== key);
    importRuleStatus = saved ? 'Rule saved.' : 'Rule draft dismissed.';
    await tick();
    importStatusElement?.focus();
  }
  let sources = $state<Source[]>([]);
  let catalog = $state<ClassificationCatalog>({ categories: [], labels: [], setup_complete: true });
  let reportFailed = $state(false);
  let entryOpen = $state(false);
  let ruleSeed = $state<RuleSeed | null>(null);
  let recordedRuleSeed = $state<RuleSeed | null>(null);
  let ruleDialog = $state<HTMLDialogElement>();
  let ruleBusy = $state(false);
  $effect(() => {
    if (ruleSeed && ruleDialog && !ruleDialog.open) ruleDialog.showModal();
  });
  function createRuleFromEntry(entry: Transaction) {
    ruleSeed = {
      description: entry.description,
      category_id: entry.category?.id ?? null,
      mark_transfer: entry.is_transfer,
      label_ids: entry.labels.map((l) => l.id),
    };
  }
  async function reloadCatalog() {
    const version = loadVersion;
    const next = await api<ClassificationCatalog>('/classification');
    if (version === loadVersion && user) catalog = next;
  }
  function addTransactionSource(source: Source) {
    sources = [...sources, source];
  }
  let loadVersion = 0;
  const importOpen = $derived(view === 'new-import' || page.state.importWorkspace === true);
  let importTrigger: HTMLElement | null = null;
  $effect(() => {
    if (!importOpen && importTrigger) {
      importTrigger.focus();
      importTrigger = null;
    }
  });
  function openImport() {
    startImport(false);
  }
  function startImport(restoreEntries: boolean) {
    resetImportReceipt();
    importTrigger = restoreEntries
      ? (userMenu?.querySelector('summary') ?? null)
      : document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    // Keep the originating view mounted so its month and filters survive the import.
    pushState(resolve('/imports/new'), { importWorkspace: true, restoreEntries });
    window.scrollTo(0, 0);
  }
  function closeImport() {
    if (view === 'new-import') void goto(resolve('/imports'), { replaceState: true });
    else history.back();
  }
  onNavigate(({ from, to, shallow }) => {
    if (shallow || !to || from?.route.id === to.route.id) return;
    importTrigger = null;
    notice = '';
    importedBatch = '';
    resetImportReceipt();
    recordedRuleSeed = null;
    entryOpen = false;
    ruleSeed = null;
    ruleBusy = false;
    if (userMenu) userMenu.open = false;
    settingsDialog?.close();
  });
  let alwaysSelection = $state(false);
  let settingsDialog: HTMLDialogElement;
  let settingsOpen = $state(false);
  const settingsSubtitle = $derived(settingsOpen ? tagline('settings') : '');
  let backupBusy = $state(false);
  let settingsBusy = $state(false);

  async function accountReplaced() {
    settingsDialog.close();
    ready = false;
    setBudgetDraftOwner(null);
    recordedRuleSeed = null;
    importedBatch = '';
    resetImportReceipt();
    onboarding = null;
    sources = [];
    catalog = { categories: [], labels: [], setup_complete: true };
    notice = 'Account data restored.';
    await tick();
    await bootstrap();
    await tick();
    document.getElementById('coinz-main')?.focus();
  }
  let palette = $state<Palette>(defaultPalette);
  function choosePalette(value: Palette) {
    palette = value;
    savePalette(value);
  }
  let userMenu = $state<HTMLDetailsElement>();
  let appearance = $state<Appearance>('system');
  function chooseAppearance(value: string) {
    appearance = parseAppearance(value);
    setAppearance(appearance);
  }
  function saveSelectionPreference(value: boolean) {
    alwaysSelection = value;
    try {
      localStorage.setItem('coinz.always-show-selection', String(value));
    } catch {
      /* Keep the preference usable without storage. */
    }
  }

  const message = (value: unknown) =>
    value instanceof Error ? value.message : 'Something went wrong. Please try again.';

  async function loadOnboarding() {
    const owner = user?.id;
    if (!owner) return;
    checkingOnboarding = true;
    onboardingError = '';
    try {
      const status = await api<OnboardingStatus>('/onboarding');
      if (user?.id !== owner) return;
      onboarding = status;
      if (status.palette && !loadPalette().choice) choosePalette(status.palette);
    } catch (cause) {
      if (user?.id !== owner) return;
      if (cause instanceof ApiError && cause.status === 401) sessionExpired();
      else onboardingError = message(cause);
    } finally {
      checkingOnboarding = false;
    }
  }

  async function updateOnboarding(next: OnboardingStatus, restoreEntries = false) {
    if (onboarding?.step === 'appearance' && next.step === 'settings' && next.palette) {
      choosePalette(next.palette);
    }
    onboarding = next;
    if (next.step === 'restored' || next.step === 'complete') void loadData();
    if (next.deferred || next.step === 'complete') {
      try {
        if (page.url.pathname !== resolve('/')) await goto(resolve('/'), { replaceState: true });
        await tick();
        if (restoreEntries) startImport(true);
        else document.getElementById('coinz-main')?.focus();
      } catch {
        error = 'Setup was saved. Open Overview to continue.';
      }
    }
  }

  async function resumeOnboarding() {
    if (checkingOnboarding) return;
    checkingOnboarding = true;
    onboardingError = '';
    try {
      onboarding = await api<OnboardingStatus>('/onboarding', 'POST', { action: 'resume' });
    } catch (cause) {
      if (cause instanceof ApiError && cause.status === 401) sessionExpired();
      else onboardingError = message(cause);
    } finally {
      checkingOnboarding = false;
    }
  }

  async function bootstrap() {
    error = '';
    ready = false;
    try {
      const session = await api<Session>('/session');
      setCsrf(session.csrf_token);
      user = session.user;
      currency.current = user?.currency ?? 'EUR';
      setBudgetDraftOwner(user?.id ?? null);
      if (user) await Promise.all([loadData(), loadOnboarding()]);
    } catch (cause) {
      error = message(cause);
    } finally {
      ready = true;
    }
  }
  onMount(() => {
    try {
      alwaysSelection = localStorage.getItem('coinz.always-show-selection') === 'true';
    } catch {
      /* Default visibility applies. */
    }
    try {
      appearance = parseAppearance(localStorage.getItem(appearanceKey));
    } catch {
      /* Follow the system. */
    }
    document.documentElement.dataset.appearance = appearance;
    palette = loadPalette().choice ?? defaultPalette;
    applyPalette(palette);
    void bootstrap();
    function revalidate() {
      if (user && !document.hidden)
        void checkSession().catch((cause) => {
          if (user) error = message(cause);
        });
    }
    window.addEventListener('coinz-session-ended', sessionExpired);
    document.addEventListener('visibilitychange', revalidate);
    window.addEventListener('focus', revalidate);
    return () => {
      window.removeEventListener('coinz-session-ended', sessionExpired);
      document.removeEventListener('visibilitychange', revalidate);
      window.removeEventListener('focus', revalidate);
    };
  });

  function sessionExpired() {
    setCsrf('');
    settingsDialog?.close();
    settingsBusy = backupBusy = importRemovalBusy = ruleBusy = false;
    ++loadVersion;
    setBudgetDraftOwner(null);
    user = null;
    onboarding = null;
    onboardingError = '';
    applyPalette(palette);
    sources = [];
    catalog = { categories: [], labels: [], setup_complete: true };
    ruleSeed = null;
    recordedRuleSeed = null;
    entryOpen = false;
    notice = '';
    importedBatch = '';
    resetImportReceipt();
    loading = false;
    error = 'Your session has ended. Please log in again.';
  }

  async function loadData() {
    const version = ++loadVersion;
    loading = true;
    error = '';
    try {
      const [nextSources, nextCatalog] = await Promise.all([
        api<Source[]>('/sources'),
        api<ClassificationCatalog>('/classification'),
      ]);
      if (version !== loadVersion) return;
      sources = nextSources;
      catalog = nextCatalog;
    } catch (cause) {
      if (version !== loadVersion) return;
      if (cause instanceof ApiError && cause.status === 401) {
        sessionExpired();
      }
      error = message(cause);
    } finally {
      if (version === loadVersion) {
        refresh += 1;
        loading = false;
      }
    }
  }

  async function login(event: SubmitEvent) {
    event.preventDefault();
    const form = new FormData(event.currentTarget as HTMLFormElement);
    busy = true;
    error = '';
    try {
      // Refresh anonymous state as well, so expired or logged-out tabs can log in again.
      const anonymous = await api<Session>('/session');
      setCsrf(anonymous.csrf_token);
      const session = await api<Session>('/login', 'POST', {
        username: form.get('username'),
        password: form.get('password'),
      });
      setCsrf(session.csrf_token);
      user = session.user;
      currency.current = user?.currency ?? 'EUR';
      setBudgetDraftOwner(user?.id ?? null);
      if (user) await Promise.all([loadData(), loadOnboarding()]);
    } catch (cause) {
      error = message(cause);
    } finally {
      busy = false;
    }
  }

  async function logout() {
    busy = true;
    try {
      await api('/logout', 'POST');
      ++loadVersion;
      setBudgetDraftOwner(null);
      user = null;
      onboarding = null;
      onboardingError = '';
      ruleSeed = null;
      recordedRuleSeed = null;
      entryOpen = false;
      sources = [];
      catalog = { categories: [], labels: [], setup_complete: true };

      notice = '';
      importedBatch = '';
      resetImportReceipt();
      await bootstrap();
    } catch (cause) {
      error = message(cause);
    } finally {
      busy = false;
    }
  }

  function entryShortcut(event: KeyboardEvent) {
    if (
      event.key !== 'F2' ||
      !event.shiftKey ||
      event.altKey ||
      event.metaKey ||
      event.ctrlKey ||
      event.defaultPrevented ||
      event.isComposing ||
      event.repeat ||
      (view !== 'home' && view !== 'entries') ||
      importOpen ||
      entryOpen ||
      userMenu?.open ||
      document.querySelector('dialog[open], [role="dialog"]:not([hidden])') ||
      (event.target instanceof HTMLElement &&
        (event.target.isContentEditable ||
          event.target.closest('input, textarea, select, [role="textbox"], [role="combobox"]')))
    )
      return;
    const trigger = document.getElementById('add-transaction');
    if (!(trigger instanceof HTMLButtonElement) || trigger.disabled) return;
    event.preventDefault();
    trigger.focus();
    openEntry();
  }

  function openEntry() {
    notice = '';
    entryOpen = true;
  }

  function recordedEntry(seed: RuleSeed) {
    recordedRuleSeed = seed;
    void changed('Transaction recorded.');
  }

  async function changed(message: string) {
    if (message === 'Transaction recorded.' || message === 'Transaction updated.')
      saveAnimation += 1;
    notice = message;
    await loadData();
  }
</script>

<svelte:window
  onkeydown={entryShortcut}
  onpointerdown={(event) => {
    if (userMenu?.open && event.target instanceof Node && !userMenu.contains(event.target))
      userMenu.open = false;
  }}
/>

<svelte:head>
  <title>coinz · A little clarity</title>
  <meta
    name="description"
    content="Your personal notebook for income, spending, and a little clarity."
  />
</svelte:head>

{#if !ready || (user && checkingOnboarding && !onboarding)}
  <main class="loading-page">
    <span class="wordmark">coinz<span>.</span></span>
    <p>{copy.loading}</p>
  </main>
{:else if !user}
  <main class="login-page">
    <section class="welcome" aria-labelledby="welcome-heading">
      <span class="wordmark"><CoinMark />coinz<span>.</span></span>
      <p class="eyebrow">A PERSONAL FINANCE NOTEBOOK</p>
      <h1 id="welcome-heading">{welcome}</h1>
      <p>Track income and spending, organise transactions and plan your month.</p>
      <span class="welcome-note">Your numbers. At your pace.</span>
    </section>
    <section class="login-panel" aria-labelledby="login-heading">
      <p class="eyebrow">WELCOME BACK</p>
      <h2 id="login-heading">Settle in.</h2>
      <p class="muted">Your notebook is right where you left it.</p>
      <form onsubmit={login}>
        <label>
          Username<input name="username" autocomplete="username" required maxlength="80" />
        </label>
        <label>
          Password<input
            name="password"
            type="password"
            autocomplete="current-password"
            required
            maxlength="128"
          />
        </label>
        {#if error}<p class="error" role="alert">{error}</p>{/if}
        <button class="button primary full" disabled={busy}>
          {busy ? 'Signing in…' : 'Log in'}
        </button>
      </form>
      <p class="setup-note">
        First visit? Create your local user with the command in the project README.
      </p>
    </section>
  </main>
{:else if onboarding && onboardingOpen}
  <Onboarding
    progress={onboarding}
    {palette}
    onupdate={updateOnboarding}
    onunauthorized={sessionExpired}
  />
{:else}
  <div class="app-shell">
    <header class="topbar">
      <a
        href={resolve(selectedMonth ? `/?month=${selectedMonth}` : '/')}
        class="wordmark"
        aria-label="coinz home"
      >
        <CoinMark />coinz<span>.</span>
      </a>
      <nav class="main-nav" aria-label="Main navigation">
        <a
          href={resolve(selectedMonth ? `/?month=${selectedMonth}` : '/')}
          aria-current={!importOpen && (view === 'home' || view === 'insights')
            ? 'page'
            : undefined}
        >
          Overview
        </a>
        <a
          href={resolve('/entries')}
          aria-current={importOpen || ['entries', 'imports', 'organize'].includes(view)
            ? 'page'
            : undefined}
        >
          Transactions
        </a>
        <a href={resolve('/categorise')} aria-current={view === 'categorise' ? 'page' : undefined}>
          Categorise
        </a>
        <a
          href={resolve(selectedMonth ? `/budgets?month=${selectedMonth}` : '/budgets')}
          aria-current={view === 'budgets' && !importOpen ? 'page' : undefined}
        >
          Budget
        </a>
      </nav>
      <details
        class="user-menu"
        bind:this={userMenu}
        use:escapeToCancel={() => {
          if (userMenu) {
            userMenu.open = false;
            userMenu.querySelector('summary')?.focus();
          }
        }}
      >
        <summary aria-label={user.username}>
          <span class="user-name">{user.username}</span><svg
            class="profile-icon"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.7"
            aria-hidden="true"
          >
            <circle cx="12" cy="8" r="3" /><path d="M5 20v-2a7 7 0 0 1 14 0v2" />
          </svg><span aria-hidden="true">▾</span>
        </summary>
        <div class="user-dropdown">
          <label>
            <span id="appearance-label">Appearance</span><select
              aria-labelledby="appearance-label"
              value={appearance}
              onchange={(event) => chooseAppearance(event.currentTarget.value)}
            >
              <option value="system">System</option><option value="light">Light</option><option
                value="dark"
              >
                Dark
              </option>
            </select>
          </label>
          <button
            class="button quiet"
            onclick={() => {
              if (userMenu) userMenu.open = false;
              settingsOpen = true;
              settingsDialog.showModal();
            }}
          >
            Settings
          </button>
          <button class="button quiet" onclick={logout} disabled={busy}>Log out</button>
        </div>
      </details>
    </header>
    <main
      id="coinz-main"
      tabindex="-1"
      class="notebook"
      class:import-page={importOpen}
      aria-busy={loading}
    >
      {#if importOpen && importReceipt}
        <h1 bind:this={importReceiptHeading} tabindex="-1">Import complete</h1>
        <p class="notice" role="status">{importReceipt}</p>
        <div class="import-receipt-actions">
          {#if importedBatch}
            <a
              class="button primary"
              data-sveltekit-reload={view === 'entries'}
              href={resolve(`/entries?import_batch=${encodeURIComponent(importedBatch)}`)}
            >
              View imported entries
            </a>
            <a
              class="button"
              href={resolve(`/categorise?import_batch=${encodeURIComponent(importedBatch)}`)}
            >
              Categorise this import
            </a>
            <a class="button" href={resolve(`/imports?batch=${encodeURIComponent(importedBatch)}`)}>
              Review import
            </a>
          {/if}
          <a class="button" href={resolve('/imports')}>View import history</a>
        </div>
        <p bind:this={importStatusElement} role="status" tabindex="-1" hidden={!importRuleStatus}>
          {importRuleStatus}
        </p>
        {#if importRuleDrafts.length}
          <ImportRuleDrafts
            drafts={importRuleDrafts}
            {catalog}
            {sources}
            onedit={(draft) => {
              editingImportDraft = importRuleDraftKey(draft);
              ruleSeed = draft;
            }}
            ondismiss={(draft) => void removeImportDraft(importRuleDraftKey(draft), false)}
          />
        {/if}
      {:else if importOpen}
        <ImportDialog
          {sources}
          {catalog}
          restoreEntries={page.state.restoreEntries === true}
          oncatalogchanged={reloadCatalog}
          initialSource=""
          onclose={() => {
            closeImport();
            void loadData();
          }}
          onimported={async (result) => {
            const summary = `${result.added} added, ${result.matched} matched, ${result.known} already processed, ${result.excluded} left for later.`;
            importedBatch = result.added > 0 ? result.batch_id : '';
            notice = `Import complete: ${summary}`;
            importRuleDrafts = result.rule_drafts ?? [];
            if (view === 'new-import' || importRuleDrafts.length) {
              importReceipt = summary;
              await tick();
              importReceiptHeading?.focus();
            } else {
              closeImport();
            }
            await loadData();
          }}
        />
      {/if}
      <div hidden={importOpen}>
        <div class="page-heading">
          <div class:transaction-title={transactionView}>
            <h1>
              {view === 'home'
                ? 'The bigger picture.'
                : view === 'insights'
                  ? 'Follow the patterns.'
                  : view === 'budgets'
                    ? 'Make room for what matters.'
                    : view === 'categorise'
                      ? 'Categorise'
                      : view === 'entries'
                        ? 'Ledger'
                        : view === 'organize'
                          ? 'Organise'
                          : 'Imports'}
            </h1>
            {#if !transactionView}<p class="muted page-subtitle">{subtitle}</p>{/if}
          </div>
          {#if transactionView}
            <div class="transaction-toolbar">
              <nav class="view-switch" aria-label="Transaction views">
                <a
                  href={resolve('/entries')}
                  aria-current={view === 'entries' ? 'page' : undefined}
                >
                  Ledger
                </a>
                <a
                  href={resolve('/imports')}
                  aria-current={view === 'imports' ? 'page' : undefined}
                >
                  Imports
                </a>
                <a
                  href={resolve('/organize')}
                  aria-current={view === 'organize' ? 'page' : undefined}
                >
                  Organise
                </a>
              </nav>
              <div class="transaction-actions">
                <button class="button" disabled={importRemovalBusy} onclick={openImport}>
                  Import CSV
                </button>
                <button
                  id="add-transaction"
                  aria-keyshortcuts={view === 'entries' ? 'Shift+F2' : undefined}
                  class="button primary"
                  disabled={importRemovalBusy}
                  onclick={openEntry}
                >
                  <span aria-hidden="true">+</span> Add transaction
                  <kbd
                    aria-hidden="true"
                    style:visibility={view === 'entries' ? 'visible' : 'hidden'}
                  >
                    Shift+F2
                  </kbd>
                </button>
              </div>
            </div>
          {:else if view === 'home' || view === 'insights'}
            <nav class="view-switch" aria-label="Overview views">
              <a
                href={resolve(selectedMonth ? `/?month=${selectedMonth}` : '/')}
                aria-current={view === 'home' ? 'page' : undefined}
              >
                Month
              </a>
              <a
                href={resolve(selectedMonth ? `/insights?month=${selectedMonth}` : '/insights')}
                aria-current={view === 'insights' ? 'page' : undefined}
              >
                Trends
              </a>
            </nav>
          {/if}
        </div>
        {#if error}<div class="error banner" role="alert">
            {#if notice === 'Transaction recorded.'}Saved, but the page could not refresh.
            {/if}{error}<button class="button quiet" onclick={loadData} disabled={loading}>
              Retry
            </button>
          </div>{/if}
        {#if notice}<p class="notice" role="status">
            {notice}
            {#if notice === 'Transaction recorded.' || notice === 'Transaction updated.'}
              {#key saveAnimation}<span class="save-coin"><CoinMark /></span>{/key}
            {/if}
            {#if importedBatch && notice.startsWith('Import complete:')}
              <a
                data-sveltekit-reload={view === 'entries'}
                href={resolve(`/entries?import_batch=${encodeURIComponent(importedBatch)}`)}
              >
                View imported entries
              </a>
              <a href={resolve(`/categorise?import_batch=${encodeURIComponent(importedBatch)}`)}>
                Categorise this import
              </a>
              <a href={resolve(`/imports?batch=${encodeURIComponent(importedBatch)}`)}>
                Review import
              </a>
            {/if}
          </p>{/if}
        {#if recordedRuleSeed}<button
            class="button quiet"
            onclick={() => {
              ruleSeed = recordedRuleSeed;
              recordedRuleSeed = null;
            }}
          >
            Create rule from the recorded entry…
          </button>{/if}
        {#if view === 'home' && onboarding?.deferred && onboarding.step !== 'complete'}
          <section class="classification-invitation" aria-label="Coinz setup">
            <p>Pick up setup where you left off.</p>
            <button class="button" disabled={checkingOnboarding} onclick={resumeOnboarding}>
              Resume setup
            </button>
          </section>
        {/if}
        {#if onboardingError}
          <p class="error" role="alert">
            {onboardingError}
            <button
              class="button quiet"
              disabled={checkingOnboarding}
              onclick={onboarding?.deferred ? resumeOnboarding : loadOnboarding}
            >
              Retry setup
            </button>
          </p>
        {/if}
        {#if view === 'organize'}<ClassificationManager
            {catalog}
            {sources}
            onchanged={changed}
            oncatalogchanged={reloadCatalog}
            onunauthorized={sessionExpired}
          />
        {:else if view === 'home'}<Dashboard
            bind:reportFailed
            onunauthorized={sessionExpired}
            {refresh}
            {catalog}
            onadd={openEntry}
            onimport={openImport}
          />
        {:else if view === 'insights'}<Insights
            {refresh}
            {catalog}
            onunauthorized={sessionExpired}
          />
        {:else if view === 'budgets'}<Budgets
            {refresh}
            owner={user.id}
            onunauthorized={sessionExpired}
          />
        {:else if view === 'categorise'}
          {@const batch = page.url.searchParams.get('import_batch')}
          {#key batch}<Queue
              {catalog}
              scope={batch ? 'Selected import' : 'All entries'}
              query={batch ? 'import_batch=' + encodeURIComponent(batch) : ''}
            />{/key}
        {:else if view === 'entries'}<EntriesWorkspace
            bind:reportFailed
            onunauthorized={sessionExpired}
            {sources}
            {catalog}
            oncatalogchanged={reloadCatalog}
            onsourcecreated={addTransactionSource}
            always={alwaysSelection}
            {refresh}
            onchanged={changed}
            oncreaterule={createRuleFromEntry}
          />
        {:else if view === 'imports'}<ImportHistory
            onunauthorized={sessionExpired}
            {refresh}
            onchanged={changed}
            initialBatch={page.url.searchParams.get('batch') ?? ''}
            bind:busy={importRemovalBusy}
          />{/if}
      </div>
      <footer>coinz · Small steps. Fewer financial mysteries.</footer>
    </main>
  </div>
{/if}

{#if entryOpen}
  <TransactionEditor
    {sources}
    {catalog}
    {refresh}
    onsourcecreated={addTransactionSource}
    oncatalogchanged={reloadCatalog}
    onunauthorized={sessionExpired}
    refreshFailed={Boolean(error) || reportFailed}
    onrecorded={recordedEntry}
    onclose={() => (entryOpen = false)}
  />
{/if}

{#if ruleSeed}
  <dialog
    bind:this={ruleDialog}
    aria-label="Create labeling rule"
    oncancel={(event) => {
      if (ruleBusy) event.preventDefault();
    }}
    onclose={() => {
      ruleSeed = null;
      editingImportDraft = null;
    }}
  >
    <RuleEditor
      {catalog}
      {sources}
      seed={ruleSeed}
      oncatalogchanged={reloadCatalog}
      onunauthorized={sessionExpired}
      onclose={() => ruleDialog?.close()}
      onsaved={async () => {
        if (editingImportDraft !== null) await removeImportDraft(editingImportDraft, true);
        else await changed('Rule saved. Existing entries stay unchanged.');
      }}
      onbusy={(value) => (ruleBusy = value)}
    />
  </dialog>
{/if}

<dialog
  oncancel={(event) => {
    if (backupBusy) event.preventDefault();
  }}
  onclose={() => (settingsOpen = false)}
  bind:this={settingsDialog}
  class="settings-panel"
  aria-labelledby="settings-title"
>
  <div class="dialog-heading">
    <h2 id="settings-title">Settings</h2>
    <button
      type="button"
      class="button quiet"
      onclick={() => settingsDialog.close()}
      disabled={backupBusy}
      aria-label="Close settings"
    >
      Close
    </button>
  </div>
  <p class="muted">{settingsSubtitle}</p>
  <p class="muted">{import.meta.env.VITE_COINZ_BUILD}</p>
  <h3>Regional preferences</h3>
  <label>
    Date format<select
      value={dateFormat.current}
      onchange={(event) => dateFormat.select(event.currentTarget.value)}
    >
      {#each dates as format (format)}<option>{format}</option>{/each}
    </select>
  </label>
  <label>
    Number format<select
      value={numberFormat.current}
      onchange={(event) => numberFormat.select(event.currentTarget.value)}
    >
      {#each numbers as format (format)}<option>{format}</option>{/each}
    </select>
  </label>
  <p class="muted">
    Date and number formats apply in this browser. Bank files use their import profile.
  </p>
  {#if user && settingsOpen}<CurrencyChoice />{/if}
  <h3>Appearance</h3>
  <div class="palette-setting">
    <PaletteSelect value={palette} onchange={choosePalette} />
  </div>
  <label class="setting-toggle">
    <input
      type="checkbox"
      checked={alwaysSelection}
      onchange={(event) => saveSelectionPreference(event.currentTarget.checked)}
    />Always show selection controls
  </label>
  <p class="muted">Otherwise controls appear on hover or focus. Touch screens always show them.</p>
  {#key settingsOpen ? user?.id : null}
    {#if user && settingsOpen}
      <AccountBackup
        username={user.username}
        disabled={importOpen || settingsBusy || importRemovalBusy}
        bind:busy={backupBusy}
        onreplaced={accountReplaced}
        onunauthorized={sessionExpired}
      />
    {/if}
    <SettingsPortability
      bind:busy={settingsBusy}
      disabled={backupBusy}
      importInProgress={importOpen}
      onrestored={loadData}
      onunauthorized={sessionExpired}
      onrestoreentries={() => {
        settingsDialog.close();
        startImport(true);
      }}
    />
  {/key}
</dialog>

<style>
  .topbar .wordmark {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
  }
  .profile-icon {
    display: none;
    width: 20px;
    height: 20px;
  }
  @media (max-width: 620px) {
    .user-menu summary {
      justify-content: center;
      min-width: 44px;
    }
    .user-name,
    .user-menu summary > span[aria-hidden] {
      display: none;
    }
    .profile-icon {
      display: block;
    }
  }
  .import-page {
    max-width: 76rem;
  }
  .import-receipt-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .user-menu {
    position: relative;
    display: block;
    margin-left: auto;
  }
  .user-menu summary {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    min-height: 44px;
    cursor: pointer;
    overflow-wrap: anywhere;
  }
  .user-dropdown {
    position: absolute;
    right: 0;
    top: 100%;
    z-index: 10;
    width: min(260px, calc(100vw - 2.5rem));
    padding: 1rem;
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 0.75rem;
    box-shadow: 0 12px 35px #0002;
    display: grid;
    gap: 0.5rem;
  }

  .palette-setting {
    margin-bottom: 1rem;
  }
  .settings-panel {
    margin: 0 0 0 auto;
    height: 100svh;
    max-height: 100svh;
    width: min(420px, 100%);
    border-radius: 0;
  }
  .settings-panel h3 {
    margin: 2rem 0 1rem;
  }
  .setting-toggle {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    margin-bottom: 1rem;
  }
  .setting-toggle input {
    width: 19px;
    min-height: 19px;
    accent-color: var(--accent);
  }
</style>
