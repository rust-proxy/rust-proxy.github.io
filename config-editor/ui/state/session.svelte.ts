import { EngineSession, isSchema, listSchemas, type SchemaInfo } from '../bridge/engine';
import { m } from '../paraglide/messages';
import type { Action, ExportFile, FieldView, SectionView, Snapshot } from '../types';

function message(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function sectionErrorCount(section: SectionView): number {
  let count = section.fields.filter(field => field.visible && field.error).length;
  for (const collection of section.collections) {
    if (!collection.visible) continue;
    for (const row of collection.rows) {
      if (row.visible) count += row.fields.filter(field => field.visible && field.error).length;
    }
    if (collection.selector?.visible && collection.selector.error) count += 1;
  }
  return count;
}

export interface SearchEntry { path: string; label: string; hint: string; section: string }

function collectSearchable(sections: SectionView[]): SearchEntry[] {
  const entries: SearchEntry[] = [];
  const push = (section: SectionView, field: FieldView) => {
    if (field.visible) entries.push({ path: field.path, label: field.label, hint: field.hint, section: section.label });
  };
  for (const section of sections) {
    if (!section.visible) continue;
    section.fields.forEach(field => push(section, field));
    for (const collection of section.collections) {
      if (!collection.visible) continue;
      for (const row of collection.rows) {
        if (row.visible) row.fields.forEach(field => push(section, field));
      }
      if (collection.selector) push(section, collection.selector);
    }
  }
  return entries;
}

interface OpenSession {
  engine: EngineSession;
  selected: string;
  reveal: boolean;
  snapshot: Snapshot;
}

type SessionState =
  | ({ phase: 'ready' | 'out-of-sync' } & OpenSession)
  | { phase: 'disposed' };

type Feedback =
  | { kind: 'message'; text: string }
  | { kind: 'copying' | 'superseded'; text: string };

/// The single mutable view of a WASM session. Components never own configuration state.
export class SessionStore {
  readonly schemas: SchemaInfo[];
  readonly locale: string;
  #state = $state.raw<SessionState>({ phase: 'disposed' });
  #feedback = $state.raw<Feedback>({ kind: 'message', text: '' });

  readonly schema = $derived(this.#state.phase === 'disposed' ? '' : this.#state.engine.schema);
  get selected(): string { return this.#state.phase === 'disposed' ? '' : this.#state.selected; }
  get reveal(): boolean { return this.#state.phase !== 'disposed' && this.#state.reveal; }
  get snapshot(): Snapshot {
    if (this.#state.phase === 'disposed') throw new Error(m.session_unavailable());
    return this.#state.snapshot;
  }
  get status(): string { return this.#feedback.text; }
  get copying(): boolean { return this.#feedback.kind !== 'message'; }

  ui = $derived(this.snapshot.ui);
  sections = $derived(this.snapshot.sections);
  visibleSections = $derived(this.sections.filter(section => section.visible));
  errors = $derived(Object.entries(this.snapshot.errors));
  exportState = $derived(this.snapshot.valid ? 'available' : this.errors.length ? 'invalid' : 'unavailable');
  valid = $derived(this.exportState === 'available');
  errorCounts = $derived.by(() => {
    const counts = new Map<string, number>();
    for (const section of this.sections) counts.set(section.name, sectionErrorCount(section));
    return counts;
  });
  searchable = $derived.by(() => collectSearchable(this.sections));

  constructor(requested = '', locale = 'zh-CN') {
    this.locale = locale;
    this.schemas = listSchemas();
    const initial = isSchema(requested, this.schemas) ? requested : (this.schemas[0]?.name ?? '');
    this.#state = this.#prepare(initial);
  }

  errorCount(section: SectionView): number {
    return this.errorCounts.get(section.name) ?? 0;
  }

  #prepare(name: string): SessionState {
    const engine = new EngineSession(name, this.locale);
    try { engine.initialize(); }
    catch (error) { this.report(message(error)); }
    try {
      return { phase: 'ready', engine, selected: '', reveal: false, snapshot: engine.snapshot('', false) };
    } catch (error) {
      engine.dispose();
      throw error;
    }
  }

  report(text: string): void {
    this.#feedback = { kind: this.copying ? 'superseded' : 'message', text };
  }

  async copy(write: (text: string) => Promise<void>): Promise<void> {
    if (this.#state.phase !== 'ready' || !this.valid || this.copying) return;
    this.#feedback = { kind: 'copying', text: this.status };
    let result: string;
    try {
      await write(this.export().text);
      result = m.export_copied();
    } catch {
      result = m.export_copy_denied();
    }
    // A pending OS write cannot be cancelled. Keep it single-flight even after an edit.
    this.#feedback = { kind: 'message', text: this.#feedback.kind === 'copying' ? result : this.status };
  }

  #refresh(selected: string, reveal: boolean): boolean {
    const current = this.#state;
    if (current.phase === 'disposed') return false;
    try {
      const snapshot = current.engine.snapshot(selected, reveal);
      if (current.phase === 'out-of-sync') this.report('');
      this.#state = { phase: 'ready', engine: current.engine, selected, reveal, snapshot };
      return true;
    } catch (error) {
      // Keep the form usable for recovery. Never display stale plaintext or export a stale view.
      const snapshot = { ...current.snapshot, valid: false, preview_lines: [] };
      this.#state = { phase: 'out-of-sync', engine: current.engine, selected, reveal, snapshot };
      this.report(message(error));
      return false;
    }
  }

  dispatch = (action: Action): boolean => {
    const current = this.#state;
    if (current.phase === 'disposed') return false;
    try {
      current.engine.dispatch(action);
      if (!this.#refresh(current.selected, current.reveal)) return false;
      this.report(action.type === 'generate' || action.type === 'generate-row' ? m.status_generated() : '');
      return true;
    } catch (error) {
      this.report(message(error));
      return false;
    }
  };

  selectSchema = (name: string) => {
    const current = this.#state;
    if (current.phase === 'disposed' || name === this.schema || !isSchema(name, this.schemas)) return;
    this.report('');
    try {
      this.#state = this.#prepare(name);
    } catch (error) {
      this.report(message(error));
      return;
    }
    current.engine.dispose();
  };

  selectOutput = (name: string) => {
    if (this.copying) this.report('');
    this.#refresh(name, this.reveal);
  };

  setReveal = (reveal: boolean) => {
    this.#refresh(this.selected, reveal);
  };

  export(): ExportFile {
    if (this.#state.phase !== 'ready') throw new Error(m.session_unavailable());
    return this.#state.engine.export(this.selected);
  }

  dispose(): void {
    if (this.#state.phase === 'disposed') return;
    const { engine } = this.#state;
    this.#state = { phase: 'disposed' };
    this.report('');
    engine.dispose();
  }
}
