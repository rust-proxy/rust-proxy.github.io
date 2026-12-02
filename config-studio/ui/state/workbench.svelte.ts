import { tick } from 'svelte';
import { focusField, focusSection } from '../lib/dom';

export type Pane = 'editor' | 'preview';

type Destination =
  | { kind: 'pane'; pane: Pane }
  | { kind: 'field'; path: string }
  | { kind: 'section'; name: string }
  | { kind: 'preview' }
  | { kind: 'search' };

/// Owns the editor/preview split, its scroll memory, and cross-pane navigation.
export class WorkbenchStore {
  pane = $state<Pane>('editor');
  #positions: Record<Pane, number> = { editor: 0, preview: 0 };
  #settledPane: Pane = 'editor';
  #pending: Destination | null = null;
  #narrow: () => boolean;

  constructor(narrow: () => boolean) {
    this.#narrow = narrow;
  }

  async #navigate(to: Destination): Promise<void> {
    this.#pending = to;
    const next = to.kind === 'pane' ? to.pane : to.kind === 'preview' ? 'preview' : 'editor';
    const switching = (to.kind === 'pane' || this.#narrow()) && next !== this.pane;
    if (switching) {
      if (this.pane === this.#settledPane) this.#positions[this.pane] = window.scrollY;
      this.pane = next;
    }
    await tick();
    if (this.#pending !== to) return;
    this.#pending = null;
    if (this.#settledPane !== this.pane) {
      this.#settledPane = this.pane;
      window.scrollTo(0, this.#positions[this.pane]);
    }
    switch (to.kind) {
      case 'field':
        focusField(to.path);
        break;
      case 'section':
        focusSection(to.name);
        break;
      case 'preview': {
        const output = document.getElementById('editor-preview');
        output?.focus();
        output?.scrollIntoView({ block: 'start' });
        break;
      }
      case 'search':
        document.getElementById('editor-search')?.focus();
        break;
      case 'pane':
        break;
    }
  }

  switchPane(pane: Pane): Promise<void> { return this.#navigate({ kind: 'pane', pane }); }
  navigateToField(path: string): Promise<void> { return this.#navigate({ kind: 'field', path }); }
  navigateToSection(name: string): Promise<void> { return this.#navigate({ kind: 'section', name }); }
  showPreview(): Promise<void> { return this.#navigate({ kind: 'preview' }); }
  skipToEditor(): Promise<void> { return this.#navigate({ kind: 'search' }); }

  reset(): void {
    this.#pending = null;
    this.#settledPane = 'editor';
    this.pane = 'editor';
    this.#positions = { editor: 0, preview: 0 };
  }
}
