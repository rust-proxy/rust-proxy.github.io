import { expect, test } from './fixtures';

for (const [story, selector] of Object.entries({
  buttons: 'button[aria-pressed="false"]',
  host: '[data-testid="field-host"]',
  password: '[data-testid="field-users.0.password"]',
  users: '.collection__add',
  preview: '.preview-doc__line',
})) {
  test(`Storybook renders ${story}`, async ({ page }) => {
    await page.goto(`iframe.html?id=config-studio--${story}&viewMode=story`);
    await expect(page.locator(selector).first()).toBeVisible();
  });
}
