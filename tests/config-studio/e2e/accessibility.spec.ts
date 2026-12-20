import AxeBuilder from '@axe-core/playwright';
import { expect, test, waitReady } from './fixtures';

for (const theme of ['latte', 'frappe', 'macchiato', 'mocha']) {
  for (const view of ['desktop', 'editor', 'preview']) {
    test(`accessible ${view} in ${theme}`, { tag: '@accessibility' }, async ({ page }) => {
      await page.setViewportSize(view === 'desktop' ? { width: 1440, height: 1000 } : { width: 390, height: 844 });
      await page.goto('?schema=tuic-client');
      await waitReady(page);
      // Measure final colors without waiting for unrelated or infinite animations.
      await page.addStyleTag({ content: '* { transition: none !important; }' });
      await page.locator('#editor-theme').selectOption(theme);
      await expect(page.locator('.shell')).toHaveAttribute('data-theme', theme);
      if (view === 'preview') {
        await page.getByRole('button', { name: /^预览与导出/ }).click();
        await expect(page.locator('#editor-preview')).toBeVisible();
      }
      const { violations } = await new AxeBuilder({ page })
        .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze();
      expect(violations.map(({ id, nodes }) => ({
        id, count: nodes.length, examples: nodes.slice(0, 3).map(n => [n.target, n.failureSummary]),
      }))).toEqual([]);
    });
  }
}
