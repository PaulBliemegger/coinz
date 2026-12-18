<script lang="ts">
  import { dateFormat, dateLabel, parseDate, stepDate } from '#lib/regional.ts';
  import { localDate } from '#lib/money.ts';
  let {
    label,
    value,
    onchange,
    required = false,
  }: {
    label: string;
    value: string;
    onchange: (iso: string) => void;
    required?: boolean;
  } = $props();
  const id = $props.id();
  let field: HTMLInputElement;
  let picker: HTMLInputElement;
  let text = $derived(dateLabel(value));
  let invalid = $derived(!!text && !parseDate(text));
  let message = $derived('Enter a valid date in ' + dateFormat.current + ' format.');
  let touched = $state(false);
  $effect(() => field.setCustomValidity(invalid ? message : ''));
  function choose(iso: string) {
    onchange(iso);
    text = dateLabel(value);
    touched = false;
  }
</script>

<div class="date-field">
  <label for={id}>{label}</label>
  <div class="date-controls">
    <input
      {id}
      bind:this={field}
      {required}
      inputmode="numeric"
      autocomplete="off"
      placeholder={dateFormat.current}
      aria-describedby={id + '-hint'}
      aria-invalid={invalid && touched}
      value={text}
      oninput={(event) => {
        text = event.currentTarget.value;
        const iso = parseDate(text);
        if (iso || (!text && !required)) choose(iso ?? '');
      }}
      onfocus={() => field.select()}
      oninvalid={() => (touched = true)}
      onblur={() => (touched = true)}
      onkeydown={(event) => {
        if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
          event.preventDefault();
          choose(stepDate(parseDate(text) ?? localDate(), event.key === 'ArrowUp' ? 1 : -1));
          field.value = text;
          field.select();
        }
      }}
    />
    <span class="calendar">
      <button
        type="button"
        class="button"
        aria-label={'Choose ' + label + ' from calendar'}
        onclick={() => {
          if (picker.showPicker) picker.showPicker();
          else picker.click();
        }}
      >
        <svg
          aria-hidden="true"
          width="22"
          height="22"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
        >
          <rect x="3" y="5" width="18" height="16" rx="3" />
          <path d="M7 3v4m10-4v4M3 10h18M8 15h2m4 0h2" />
        </svg>
      </button>
      <input
        type="date"
        min="0001-01-01"
        max="9999-12-31"
        bind:this={picker}
        aria-label={label + ' calendar'}
        {value}
        tabindex="-1"
        onchange={() => {
          if (picker.value) choose(picker.value);
          picker.value = value;
          field.focus();
        }}
      />
    </span>
  </div>
  <small id={id + '-hint'} class:error={invalid && touched}>
    {invalid && touched ? message : dateFormat.current}
  </small>
</div>

<style>
  .date-field label {
    margin: 0;
  }
  .date-field {
    min-width: 0;
    display: grid;
    gap: 0.25rem;
    align-content: start;
  }
  .date-controls {
    display: flex;
    gap: 0.25rem;
    min-width: 0;
  }
  .date-controls > input {
    min-width: 0;
    width: 100%;
  }
  .calendar {
    position: relative;
  }
  .calendar button {
    font-size: 1.4rem;
    padding: 0;
    width: 44px;
    height: 100%;
  }
  .calendar input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    opacity: 0;
    pointer-events: none;
    min-width: 0;
  }
  small {
    font-size: 0.875rem;
  }
</style>
