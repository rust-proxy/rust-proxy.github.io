<script lang="ts">
  import NativeSelect from './ui/NativeSelect.svelte';
  import { m } from '../paraglide/messages';
  import { useSession, useWorkbench } from '../state/context';

  const session = useSession();
  const workbench = useWorkbench();
  let active = $state('');

  $effect(() => {
    const names = session.sections.filter(section => section.visible).map(section => section.name);
    let frame = 0;
    const update = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        const elements = names.map(name => document.getElementById(`section-${name}`)).filter((element): element is HTMLElement => !!element && element.getClientRects().length > 0);
        if (!elements.length) {
          active = '';
          return;
        }
        const atBottom = window.scrollY > 0 && window.scrollY + window.innerHeight >= document.documentElement.scrollHeight - 2;
        const current = atBottom ? elements.at(-1) : elements.filter(element => element.getBoundingClientRect().top <= 140).at(-1) ?? elements[0];
        active = current?.id.replace('section-', '') ?? '';
      });
    };
    update();
    const observer = new ResizeObserver(update);
    const form = document.getElementById('editor-form');
    if (form) observer.observe(form);
    window.addEventListener('scroll', update, { passive: true });
    window.addEventListener('resize', update);
    return () => { observer.disconnect(); cancelAnimationFrame(frame); window.removeEventListener('scroll', update); window.removeEventListener('resize', update); };
  });
</script>

<nav class="section-nav" aria-label={m.nav_sections()}>
  <p>{m.nav_directory()}</p>
  <label class="section-nav__picker" for="editor-section-picker">{m.nav_sections()}
    <NativeSelect id="editor-section-picker" value={active} onchange={(event) => workbench.navigateToSection(event.currentTarget.value)}>
      {#each session.visibleSections as section (section.name)}<option value={section.name}>{section.label}{session.errorCount(section) ? m.nav_option_error({ count: session.errorCount(section) }) : ''}</option>{/each}
    </NativeSelect>
  </label>
  {#each session.visibleSections as section (section.name)}
    <button type="button" data-testid="section-nav-item" aria-current={active === section.name ? 'location' : undefined} onclick={() => workbench.navigateToSection(section.name)}>
      <span>{section.label}</span>
      {#if session.errorCount(section)}<span class="section-nav__error-count" aria-label={m.nav_error_count({ count: session.errorCount(section) })}>{session.errorCount(section)}</span>{/if}
    </button>
  {/each}
  <a href="#editor-preview" onclick={(event) => { event.preventDefault(); workbench.showPreview(); }}>{m.nav_view_preview()}</a>
</nav>

<style>
  .section-nav { position: sticky; top: 24px; display: grid; gap: 5px; }
  .section-nav p {
    font-size: 11px;
    letter-spacing: .14em;
    text-transform: uppercase;
    color: var(--color-text-muted);
    margin: 4px 0 14px 10px;
  }
  .section-nav button {
    display: flex;
    align-items: baseline;
    gap: 10px;
    border-color: transparent;
    background: transparent;
    text-align: left;
    font-size: 12px;
    padding: 10px;
  }
  .section-nav a {
    display: inline-flex;
    justify-content: center;
    margin: 18px 0;
    padding: 9px 12px;
    font-size: 12px;
    font-weight: 600;
    text-decoration: none;
    white-space: nowrap;
    border-radius: var(--radius-sm);
    background: var(--color-accent);
    color: var(--color-on-accent);
  }
  .section-nav a:hover { background: var(--color-accent-strong); }
  .section-nav button[aria-current] {
    background: var(--color-accent-soft);
    color: var(--color-accent);
    border-color: color-mix(in srgb, var(--color-accent) 28%, transparent);
  }
  .section-nav__error-count {
    margin-inline-start: auto;
    border-radius: 999px;
    padding: 0 7px;
    color: var(--color-danger);
    background: var(--color-danger-soft);
    font-size: 11px;
  }
  .section-nav__picker { display: none; }
  @media (min-width: 1280px) {
    .section-nav { max-height: calc(100dvh - 48px); overflow-y: auto; }
  }
  @media (max-width: 1279px) {
    .section-nav {
      grid-column: 1 / -1;
      position: static;
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 10px 14px;
      border: 1px solid var(--color-border);
      border-radius: var(--radius-md);
      background: var(--color-surface);
      box-shadow: var(--shadow-card);
    }
    .section-nav > button, .section-nav > p { display: none; }
    .section-nav a { margin: 0; }
    .section-nav__picker { display: flex; align-items: center; gap: 12px; min-width: 0; font-size: 12px; }
    .section-nav__picker :global(select) { min-width: 0; max-width: 100%; }
  }
  @media (max-width: 959px) {
    .section-nav > a { display: none; }
    .section-nav__picker { width: 100%; }
    .section-nav__picker :global(select) { flex: 1; }
  }
</style>
