import { expect, test } from '@playwright/test';

for (const width of [320, 1280]) {
  test(`Wind header switches between matching articles at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 });
    const article = 'guide/getting-started/';
    await page.goto(`/wind/zh/${article}`);
    const header = page.getByRole('banner');
    const chinese = header.getByRole('link', { name: '简体中文', exact: true });
    const english = header.getByRole('link', { name: 'English', exact: true });

    await expect(chinese).toBeInViewport({ ratio: 1 });
    await expect(english).toBeInViewport({ ratio: 1 });
    const search = header.locator('label[for="__search"]:visible, .md-search__button:visible');
    await expect(search).toBeInViewport({ ratio: 1 });
    const languageEnd = await english.evaluate(link => link.getBoundingClientRect().right);
    const searchStart = await search.evaluate(control => control.getBoundingClientRect().left);
    expect(searchStart - languageEnd).toBeGreaterThanOrEqual(8);
    await expect(chinese).toHaveAttribute('aria-current', 'page');
    await expect(chinese).toHaveCSS('text-decoration-line', 'underline');
    await english.click();
    await expect(page).toHaveURL(`/wind/en/${article}`);
    await expect(english).toHaveAttribute('aria-current', 'page');
    await expect(english).toHaveCSS('text-decoration-line', 'underline');
    await expect(chinese).not.toHaveAttribute('aria-current', 'page');
    await chinese.click();
    await expect(page).toHaveURL(`/wind/zh/${article}`);
  });
}
