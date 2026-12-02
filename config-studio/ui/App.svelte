<script lang="ts">
  import AppHeader from './components/AppHeader.svelte';
  import FieldSearch from './components/FieldSearch.svelte';
  import FormSection from './components/FormSection.svelte';
  import PreviewPanel from './components/PreviewPanel.svelte';
  import SectionNav from './components/SectionNav.svelte';
  import { m } from './paraglide/messages';
  import { setSessions } from './state/context';
  import type { LocaleStore } from './state/locale.svelte';
  import type { SessionStore } from './state/session.svelte';
  import type { ThemeStore } from './state/theme.svelte';
  import type { WorkbenchStore } from './state/workbench.svelte';

  let { session, theme, workbench, locale }: { session: SessionStore; theme: ThemeStore; workbench: WorkbenchStore; locale: LocaleStore } = $props();
  // svelte-ignore state_referenced_locally
  setSessions(session, workbench);
  const view = $derived(session.snapshot);

  $effect(() => {
    void session.schema;
    workbench.reset();
  });
</script>

<svelte:head><title>{view.ui.brand} {view.ui.title} · Config Studio</title></svelte:head>

<div class="shell" data-theme={theme.current}>
  <a class="skip-link" href="#editor-form" onclick={(event) => { event.preventDefault(); workbench.skipToEditor(); }}>{m.skip_to_form()}</a>
  <AppHeader {theme} {locale} />
  <main id="editor" data-ready="true">
    <div class="page-heading">
      <div>
        {#if view.ui.eyebrow}<p class="page-heading__eyebrow">{view.ui.eyebrow}</p>{/if}
        <h1>{view.ui.title}</h1>
        {#if view.ui.description}<p class="page-heading__intro">{view.ui.description}</p>{/if}
      </div>
      <p class="privacy-note">{m.privacy_details()}</p>
    </div>
    {#if view.mode}
      {@const mode = view.mode}
      <div class="schema-modes" role="group" aria-label={mode.label}>
        {#each mode.options as [value, label] (value)}
          <button type="button" data-mode={value} aria-pressed={mode.value === value}
            onclick={() => session.dispatch({ type: 'set', field: mode.key, value })}>{label}</button>
        {/each}
      </div>
    {/if}
    <div class="pane-switch" role="group" aria-label={m.pane_group_label()}>
      <button type="button" aria-pressed={workbench.pane === 'editor'} onclick={() => workbench.switchPane('editor')}>{m.pane_editor()}</button>
      <button type="button" aria-pressed={workbench.pane === 'preview'} onclick={() => workbench.switchPane('preview')}>{m.pane_preview()}{session.errors.length ? ` · ${session.errors.length}` : ''}</button>
    </div>
    <div class="workspace" data-pane={workbench.pane}>
      <SectionNav />
      <form id="editor-form" class="editor-form" aria-label={m.pane_editor()} autocomplete="off" onsubmit={(event) => event.preventDefault()}>
        {#key session.schema}
          <FieldSearch />
          {#each view.sections as section (section.name)}
            <FormSection {section} />
          {/each}
        {/key}
      </form>
      <PreviewPanel />
    </div>
    <div class={`status-bar${session.status ? ' status-bar--visible' : ''}`} role="status" aria-live="polite" data-testid="status-bar">{session.status}</div>
  </main>
</div>

<style>
  .shell {
    min-height: 100vh;
    color: var(--color-text);
    background:
      radial-gradient(1100px 520px at 82% -12%, color-mix(in srgb, var(--color-accent) 12%, transparent), transparent 70%),
      var(--color-bg);
    font-size: 14px;
    line-height: 1.6;
  }
  .skip-link {
    position: fixed;
    top: -100px;
    left: 16px;
    z-index: 50;
    padding: 12px 16px;
    border: 1px solid var(--color-border);
    border-radius: var(--radius-sm);
    background: var(--color-surface);
    color: var(--color-text);
    box-shadow: var(--shadow-pop);
  }
  .skip-link:focus { top: 10px; }
  #editor {
    max-width: 1616px;
    padding: 26px 28px 22px;
    margin: auto;
  }
  .page-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 24px;
    margin-bottom: 22px;
  }
  .page-heading > div { max-width: 800px; }
  .page-heading__eyebrow {
    color: var(--color-accent);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: .12em;
    text-transform: uppercase;
    margin: 0 0 8px;
  }
  .page-heading h1 {
    font-size: clamp(22px, 2.2vw, 30px);
    letter-spacing: -.03em;
    line-height: 1.25;
    margin: 0;
  }
  .page-heading__intro { color: var(--color-text-muted); margin: 8px 0 0; font-size: 13px; }
  .privacy-note {
    flex: none;
    margin: 0;
    font-size: 12px;
    color: var(--color-text-muted);
  }
  .schema-modes { display: flex; flex-wrap: wrap; gap: 8px; margin-bottom: 24px; }
  .schema-modes button { font-size: 12px; padding-inline: 16px; }
  .pane-switch { display: none; }
  .workspace {
    display: grid;
    grid-template-columns: 188px minmax(0, 1fr) minmax(0, .78fr);
    gap: 20px;
    align-items: start;
  }
  .editor-form { min-width: 0; scroll-margin-top: 24px; }
  .status-bar {
    position: fixed;
    bottom: 24px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 30;
    max-width: calc(100vw - 32px);
    font-size: 12px;
  }
  .status-bar--visible {
    padding: 12px 18px;
    border: 1px solid var(--color-border-strong);
    border-radius: 999px;
    background: var(--color-text);
    color: var(--color-surface);
    box-shadow: var(--shadow-float);
  }
  @media (max-width: 1279px) {
    .workspace { grid-template-columns: minmax(0, 1fr) minmax(0, .78fr); }
    .page-heading { align-items: flex-start; }
  }
  @media (max-width: 959px) {
    .workspace { grid-template-columns: minmax(0, 1fr); gap: 16px; }
    .page-heading { display: block; }
    .privacy-note { margin-top: 8px; }
    .pane-switch {
      position: sticky;
      top: 0;
      z-index: 15;
      display: flex;
      gap: 8px;
      padding: 10px 0;
      margin-bottom: 16px;
      background: var(--color-bg);
    }
    .pane-switch button { flex: 1; }
    .pane-switch button[aria-pressed="true"] { background: var(--color-accent); color: var(--color-on-accent); border-color: var(--color-accent); }
    [data-pane="editor"] > :global(.preview),
    [data-pane="preview"] > .editor-form,
    [data-pane="preview"] > :global(.section-nav) { display: none; }
  }
  @media (max-width: 480px) {
    #editor { padding: 18px 16px; }
    .page-heading { margin-bottom: 12px; }
  }
  .pane-switch button { transition: none; }
</style>
