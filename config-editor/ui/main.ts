import { mount, unmount } from 'svelte';
import init from '../pkg/engine';
import wasmUrl from '../pkg/engine_bg.wasm?url';
import { m } from './paraglide/messages';
import App from './App.svelte';
import { LocaleStore } from './state/locale.svelte';
import { SessionStore } from './state/session.svelte';
import { ThemeStore } from './state/theme.svelte';
import { ViewportStore } from './state/viewport.svelte';
import { readSchemaParam, writeSchemaParam } from './state/url';
import { WorkbenchStore } from './state/workbench.svelte';
import './styles/index.css';

// The module owns resources from acquisition through mount failure or hot disposal.
const lifetime = new AbortController();
const cleanup: (() => void)[] = [];
function dispose() {
  lifetime.abort();
  while (cleanup.length) cleanup.pop()?.();
}
import.meta.hot?.dispose(dispose);

async function start() {
  const loading = document.getElementById('editor-loading');
  try {
    const locale = new LocaleStore();
    await init({ module_or_path: wasmUrl });
    if (lifetime.signal.aborted) return;
    const target = document.getElementById('app');
    if (!target) throw new Error(m.main_mount_missing());
    const request = readSchemaParam(window.location.search);
    const session = new SessionStore(request ?? '', locale.current);
    cleanup.push(() => session.dispose());
    if (request !== null && request !== session.schema) writeSchemaParam(session.schema);
    const viewport = new ViewportStore();
    cleanup.push(() => viewport.dispose());
    const theme = new ThemeStore();
    const workbench = new WorkbenchStore(() => viewport.narrow);
    cleanup.push(() => workbench.reset());
    const app = mount(App, { target, props: { session, theme, workbench, locale } });
    cleanup.push(() => { void unmount(app); });
    loading?.remove();
  } catch (error) {
    if (lifetime.signal.aborted) return;
    dispose();
    console.error(error);
    if (loading) {
      loading.setAttribute('role', 'alert');
      loading.textContent = m.main_load_failed();
    }
  }
}

void start();
