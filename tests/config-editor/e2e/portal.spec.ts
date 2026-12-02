import { expect, test } from '@playwright/test';

for (const [languages, expected] of [
  [['en-GB', 'zh-CN'], 'en'],
  [['zh-TW', 'en-US'], 'zh-CN'],
  [['fr-FR', 'en-US'], 'en'],
  [['ja-JP'], 'zh-CN'],
] as const) {
  test(`portal language for ${languages.join(', ')}`, async ({ page }) => {
    await page.addInitScript(preferences => {
      Object.defineProperty(navigator, 'languages', { get: () => preferences });
    }, languages);
    await page.goto('/');

    const english = expected === 'en';
    const title = english ? 'rust-proxy Docs' : 'rust-proxy 文档';
    await expect(page.locator('html')).toHaveAttribute('lang', expected);
    await expect(page).toHaveTitle(title);
    await expect(page.getByRole('heading', { name: title })).toBeVisible();
    await expect(page.getByRole('link', { name: /TUIC/ })).toContainText(english ? 'User Guide' : '用户手册');
    await expect(page.getByRole('link', { name: english ? /Config Editor/ : /配置编辑器/ })).toHaveAttribute('href', '/config-editor/');
    await expect(page.getByRole('link', { name: /Wind/ })).toHaveAttribute('href', english ? '/wind/en/' : '/wind/zh/');
  });
}

test.describe('without JavaScript', () => {
  test.use({ javaScriptEnabled: false });

  test('portal keeps its Chinese title and links', async ({ page }) => {
    await page.goto('/');
    await expect(page).toHaveTitle('rust-proxy 文档');
    await expect(page.getByRole('link', { name: /用户手册/ })).toHaveAttribute('href', '/tuic/');
  });
});
