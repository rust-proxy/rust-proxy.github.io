<script lang="ts">
  import Button from './ui/Button.svelte';
  import Input from './ui/Input.svelte';
  import NativeSelect from './ui/NativeSelect.svelte';
  import Dices from '@lucide/svelte/icons/dices';
  import { m } from '../paraglide/messages';
  import { useSession } from '../state/context';
  import type { FieldView } from '../types';

  let { field, row }: { field: FieldView; row?: { collection: string; id: string } } = $props();
  const session = useSession();
  const id = $derived(`field-${field.path}`);
  const described = $derived([field.hint && `${id}-hint`, field.error && `${id}-error`].filter(Boolean).join(' ') || undefined);
  const classes = $derived(field.kind === 'toggle' ? 'field field--toggle' : 'field');

  function change(value: string) {
    session.dispatch(row ? { type: 'set-row', ...row, field: field.key, value } : { type: 'set', field: field.key, value });
  }
</script>

<div class={classes} hidden={!field.visible}>
  <label for={id}>{field.label}</label>
  {#if field.kind === 'toggle'}
    <input {id} data-testid={id} type="checkbox" checked={field.value === 'true'}
      aria-describedby={described} aria-invalid={!!field.error}
      onchange={(event) => change(String(event.currentTarget.checked))} />
  {:else if field.kind === 'select'}
    <NativeSelect {id} data-testid={id} value={field.value} aria-describedby={described} aria-invalid={!!field.error}
      onchange={(event) => change(event.currentTarget.value)}>
      {#each field.options as [value, label] (value)}
        <option {value}>{label}</option>
      {/each}
    </NativeSelect>
  {:else}
    <Input {id} data-testid={id} type={field.kind === 'number' ? 'text' : field.kind}
      value={field.value} placeholder={field.placeholder} autocomplete="off" spellcheck="false"
      inputmode={field.kind === 'number' ? 'numeric' : undefined}
      aria-describedby={described} aria-invalid={!!field.error}
      oninput={(event) => change(event.currentTarget.value)} />
  {/if}
  {#if field.hint}<span id={`${id}-hint`} class="field-hint">{field.hint}</span>{/if}
  {#if field.error}<span id={`${id}-error`} class="field-error">{field.error}</span>{/if}
  {#if !row && field.generated}
    <Button onclick={() => session.dispatch({ type: 'generate', field: field.key })}><Dices size={15} aria-hidden="true" />{m.field_generate()}</Button>
  {/if}
</div>

<style>
  .field { display: grid; gap: 6px; min-width: 0; }
  .field > label { font-size: 12px; font-weight: 600; }
  .field :global(input:not([type="checkbox"])), .field :global(select) { width: 100%; min-width: 0; background: transparent; }
  .field > :global(button) { justify-self: start; font-size: 12px; }
  .field--toggle {
    grid-template-columns: 1fr 20px;
    align-items: center;
    padding: 12px 0;
    border-bottom: 1px solid var(--color-border);
  }
  .field--toggle > label { cursor: pointer; }
  .field--toggle > :global(input) { grid-column: 2; grid-row: 1; }
  .field--toggle > span { grid-column: 1 / -1; }
</style>
