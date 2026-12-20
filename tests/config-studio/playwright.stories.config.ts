import { defineConfig } from '@playwright/test';
import { target } from './playwright.base';

export default defineConfig(target({
  directory: '.cache/storybook',
  prefix: '/',
  port: 4176,
  testMatch: ['stories.spec.ts'],
}));
