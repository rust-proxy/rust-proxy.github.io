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
    await expect(page.getByRole('heading')).toHaveCount(1);
    await expect(page.getByRole('main').getByRole('link')).toHaveCount(4);
    await expect(page.getByRole('link', { name: english ? /Engineering Blog/ : /开发博客/ })).toHaveAttribute('href', '/blog/');
    await expect(page.getByRole('heading', { name: title })).toBeVisible();
    await expect(page.getByRole('link', { name: /TUIC/ })).toHaveAccessibleName(
      english ? 'TUIC User Guide (Simplified Chinese only)' : 'TUIC 用户手册',
    );
    await expect(page.getByRole('link', { name: english ? /Config Studio/ : /配置工作室/ })).toHaveAttribute('href', '/config-studio/');
    await expect(page.getByRole('link', { name: /Wind/ })).toHaveAttribute('href', english ? '/wind/en/' : '/wind/zh/');
  });
}

test('mobile language toggle updates the title and Wind destination', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 800 });
  await page.addInitScript(() => Object.defineProperty(navigator, 'languages', { value: ['zh-CN'] }));
  await page.goto('/');
  for (const [label, title, path] of [
    ['English', 'rust-proxy Docs', '/wind/en/'],
    ['中文', 'rust-proxy 文档', '/wind/zh/'],
  ]) {
    await page.getByRole('button', { name: label }).click();
    await expect(page).toHaveTitle(title);
    await expect(page.getByRole('link', { name: /Wind/ })).toHaveAttribute('href', path);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(360);
  }
});

test('legacy Config Editor links open the same schema and language in Config Studio', async ({ page }) => {
  await page.goto('/config-editor/?schema=tuic-client&lang=en#editor-preview');
  await expect(page).toHaveURL(/\/config-studio\/\?schema=tuic-client&lang=en#editor-preview$/);
  await expect(page).toHaveTitle('TUIC Client configuration editor · Config Studio');
  await expect(page.getByRole('combobox', { name: 'Schema' })).toHaveValue('tuic-client');
});

test.describe('without JavaScript', () => {
  test.use({ javaScriptEnabled: false });

  test('portal keeps its Chinese title and links', async ({ page }) => {
    await page.goto('/');
    await expect(page).toHaveTitle('rust-proxy 文档');
    await expect(page.getByRole('button')).toHaveCount(0);
    await expect(page.getByRole('heading')).toHaveCount(1);
    await expect(page.getByRole('main').getByRole('link')).toHaveCount(4);
    await expect(page.getByRole('link', { name: /开发博客/ })).toHaveAttribute('href', '/blog/');
    await expect(page.getByRole('link', { name: /用户手册/ })).toHaveAttribute('href', '/tuic/');
    await expect(page.getByRole('link', { name: /配置工作室/ })).toHaveAttribute('href', '/config-studio/');
    await expect(page.getByRole('link', { name: /Wind/ })).toHaveAttribute('href', '/wind/zh/');
  });
});
