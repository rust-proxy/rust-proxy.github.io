const NARROW_QUERY = '(max-width: 959px)';
const MEDIUM_QUERY = '(max-width: 1279px)';

/// A single source of truth for the layout breakpoints used across the workbench.
export class ViewportStore {
  layout = $state<'narrow' | 'medium' | 'wide'>('wide');

  get narrow(): boolean { return this.layout === 'narrow'; }
  get medium(): boolean { return this.layout !== 'wide'; }
  #cleanup?: () => void;

  constructor() {
    if (typeof window === 'undefined') return;
    const narrow = window.matchMedia(NARROW_QUERY);
    const medium = window.matchMedia(MEDIUM_QUERY);
    const sync = () => {
      this.layout = narrow.matches ? 'narrow' : medium.matches ? 'medium' : 'wide';
    };
    sync();
    narrow.addEventListener('change', sync);
    medium.addEventListener('change', sync);
    this.#cleanup = () => {
      narrow.removeEventListener('change', sync);
      medium.removeEventListener('change', sync);
    };
  }

  dispose(): void {
    this.#cleanup?.();
    this.#cleanup = undefined;
  }
}
