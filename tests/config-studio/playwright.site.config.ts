import { defineConfig } from '@playwright/test';
import { target } from './playwright.base';

// Assembled Pages build at the deployment prefix; used by CI and `just browser-site`.
export default defineConfig(
  target({
    directory: 'site',
    prefix: '/config-studio/',
    port: 4174,
    testMatch: ['editor.spec.ts', 'visual.spec.ts', 'accessibility.spec.ts', 'portal.spec.ts', 'wind-languages.spec.ts'],
  }),
);
