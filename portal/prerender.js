import { createServer } from 'vite';
import { readFile, writeFile } from 'node:fs/promises';

// Use the same component for the static Chinese fallback and browser hydration.
const server = await createServer({ server: { middlewareMode: true, hmr: false }, appType: 'custom' });
try {
  const { default: App } = await server.ssrLoadModule('/App.svelte');
  const { render } = await server.ssrLoadModule('svelte/server');
  const { body } = render(App);
  const path = 'dist/index.html';
  const html = await readFile(path, 'utf8');
  const root = '<div id="app"></div>';
  if (!html.includes(root)) throw new Error('Missing portal mount point');
  await writeFile(path, html.replace(root, () => '<div id="app">' + body + '</div>'));
} finally {
  await server.close();
}
