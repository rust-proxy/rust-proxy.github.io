<script lang="ts">
  import Button from './ui/Button.svelte';
  import NativeSelect from './ui/NativeSelect.svelte';
  import { m } from '../paraglide/messages';
  import ExportActions from './ExportActions.svelte';
  import Notices from './Notices.svelte';
  import PreviewDocument from './PreviewDocument.svelte';
  import { useSession, useWorkbench } from '../state/context';

  const session = useSession();
  const workbench = useWorkbench();
  const view = $derived(session.snapshot);
  const errors = $derived(session.errors);
  const visibleOutputs = $derived(view.outputs.filter(output => output.visible));
  const format = $derived(view.format?.value ?? 'json');
</script>

<aside id="editor-preview" class="preview" aria-label={m.preview_region()} tabindex="-1">
  <div class="preview__top">
    <h2>{m.preview_title()}</h2>
    <span class="preview__validity" role="status" data-valid={String(view.valid)}>
      {session.exportState === 'available' ? m.preview_exportable() : session.exportState === 'invalid' ? m.preview_invalid({ count: errors.length }) : m.preview_unavailable()}
    </span>
  </div>
  {#if visibleOutputs.length > 1 || view.format}
    <div class="preview__toolbar">
      {#if visibleOutputs.length > 1}
        <div class="preview__tabs" role="group" aria-label={m.preview_type()}>
          {#each visibleOutputs as output (output.name)}
            <Button aria-pressed={view.selected === output.name}
              onclick={() => session.selectOutput(output.name)}>{output.label}</Button>
          {/each}
        </div>
      {/if}
      {#if view.format}
        {@const field = view.format}
        <NativeSelect id={`field-${field.key}`} data-testid={`field-${field.key}`} aria-label={field.label} value={field.value}
          onchange={(event) => session.dispatch({ type: 'set', field: field.key, value: event.currentTarget.value })}>
          {#each field.options as [value, label] (value)}
            <option {value}>{label}</option>
          {/each}
        </NativeSelect>
      {/if}
    </div>
  {/if}
  <div class="preview__filebar">
    <strong>{view.filename}</strong>
    <label for="editor-reveal">
      <input id="editor-reveal" type="checkbox" checked={session.reveal} onchange={(event) => session.setReveal(event.currentTarget.checked)} />
      {m.preview_reveal()}
    </label>
  </div>
  <details class="preview__errors" hidden={!errors.length} open>
    <summary>{m.preview_errors_summary({ count: errors.length })}</summary>
    <p>{m.preview_errors_intro()}</p>
    <ul>{#each errors as [key, message] (key)}
      <li><Button data-testid="error-link" onclick={() => workbench.navigateToField(key)}>{message}</Button></li>
    {/each}</ul>
  </details>
  {#if view.preview_lines.length}
    <PreviewDocument lines={view.preview_lines} {format} />
  {:else}
    <div class="preview__code"><code>{m.preview_unavailable()}</code></div>
  {/if}
  <ExportActions />
    <div class="preview__notes"><p class="field-hint">{view.ui.export_hint}</p>{#if view.command}<code class="preview__command" data-testid="export-command">{view.command}</code>{/if}<Notices notices={view.notices} /></div>
</aside>

<style>
  .preview {
    min-width: 0;
    position: sticky;
    top: 24px;
    display: flex;
    flex-direction: column;
    max-height: calc(100dvh - 48px);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-lg);
    background: var(--color-surface);
    box-shadow: var(--shadow-card);
    overflow: clip;
    scroll-margin-top: 24px;
  }
  .preview__top, .preview__toolbar, .preview__filebar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 12px 16px;
    flex-wrap: wrap;
  }
  .preview__top { border-bottom: 1px solid var(--color-border); }
  .preview__top h2 { font-size: 14px; margin: 0; }
  .preview__validity { font-size: 11px; color: var(--color-danger); }
  .preview__validity[data-valid="true"] { color: var(--color-success); }
  .preview__tabs { display: flex; flex-wrap: wrap; gap: 6px; }
  .preview__toolbar :global(select) { margin-inline-start: auto; }
  .preview__tabs :global(button), .preview__toolbar :global(select) { font-size: 11px; min-height: 34px; padding: 6px 10px; }

  .preview__filebar {
    background: var(--color-surface-raised);
    border-block: 1px solid var(--color-border);
    font-size: 11px;
    padding-block: 10px;
    color: var(--color-text-muted);
  }
  .preview__filebar strong { overflow-wrap: anywhere; min-width: 0; color: var(--color-text); }
  .preview__filebar label { display: flex; align-items: center; gap: 7px; white-space: nowrap; }

  .preview__errors {
    padding: 12px 20px;
    font-size: 11px;
    border-bottom: 1px solid var(--color-border);
    background: var(--color-danger-soft);
    max-height: 120px;
    overflow: auto;
    flex-shrink: 0;
  }
  .preview__errors p { margin: 0 0 6px; color: var(--color-danger); }
  .preview__errors ul { padding-left: 16px; margin: 0; }
  .preview__errors :global(button) {
    background: transparent;
    padding: 4px 0;
    border: 0;
    min-height: 0;
    text-align: left;
    font-size: 11px;
    text-decoration: underline;
    color: var(--color-danger);
  }
  .preview__errors summary { font-weight: 600; color: var(--color-danger); }

  .preview__code {
    background: var(--color-surface-raised);
    max-height: 48vh;
    min-height: 100px;
    flex: 1 1 auto;
    overflow: auto;
    padding: 20px;
    scrollbar-width: thin;
    color: var(--color-text-muted);
  }
  .preview__notes { padding: 0 20px 20px; max-height: 120px; overflow: auto; flex-shrink: 0; }
  .preview__command {
    display: block;
    border: 1px solid var(--color-border);
    border-radius: var(--radius-sm);
    padding: 10px 12px;
    background: var(--color-surface-raised);
    font-size: 11px;
    overflow-wrap: anywhere;
  }
  @media (max-width: 959px) {
    .preview { position: static; max-height: none; }
    .preview__notes { max-height: none; }
  }
  @media (max-height: 740px) {
    .preview { position: static; max-height: none; }
    .preview__notes { max-height: none; }
  }
</style>
