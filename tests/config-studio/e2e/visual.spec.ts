import { expect, field, test, waitReady } from './fixtures';
import type { Page } from '@playwright/test';

test.describe.configure({ retries: 0 });

async function editor(page: Page, theme: string, mobile: boolean) {
  await page.setViewportSize(mobile ? { width: 390, height: 844 } : { width: 1440, height: 1000 });
  await page.goto('?schema=tuic-client');
  await waitReady(page);
  await field(page, 'users.0.uuid').fill('00000000-0000-4000-8000-000000000000');
  await field(page, 'users.0.password').fill('snapshot-password');
  await field(page, 'host').fill('tuic.example.com');
  await page.locator('#editor-theme').selectOption(theme);
  await page.evaluate(async () => {
    await document.fonts.ready;
    (document.activeElement as HTMLElement | null)?.blur();
    window.scrollTo(0, 0);
  });
}

test.beforeEach(({ browserName }) => {
  test.skip(process.platform !== 'linux' || browserName !== 'chromium', 'Linux Chromium baselines');
});

for (const theme of ['latte', 'mocha']) {
  for (const mobile of [false, true]) {
    const name = `editor-${theme}${mobile ? '-mobile' : ''}`;
    test(name, { tag: '@visual' }, async ({ page }) => {
      await editor(page, theme, mobile);
      await expect(page).toHaveScreenshot(`${name}.png`, { maxDiffPixelRatio: 0.002 });
    });
  }
}

for (const theme of ['latte', 'frappe', 'macchiato', 'mocha']) {
  for (const pane of ['editor', 'preview']) {
    test(`pane switch in ${theme} / ${pane}`, { tag: '@visual' }, async ({ page }) => {
      await editor(page, theme, true);
      const panes = page.locator('.pane-switch');
      if (pane === 'preview') {
        await panes.locator('[aria-pressed="false"]').click();
        await page.mouse.move(0, 0);
        await expect(page.locator('#editor-preview')).toBeVisible();
      }
      await expect(panes).toHaveScreenshot(`panes-${pane}-${theme}.png`);
    });
  }
}
