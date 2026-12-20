import { readFileSync } from 'node:fs';
import { click, expect, field, lineWith, previewLines, previewText, section, test, waitReady } from './fixtures';
import { checkLayout } from './layout';

async function output(page: Parameters<typeof previewText>[0], format = 'json'): Promise<Record<string, any>> {
  await field(page, 'format').selectOption(format);
  return JSON.parse(await previewText(page)) as Record<string, any>;
}

const scheme = (page: Parameters<typeof previewText>[0]) => page.getByRole('combobox', { name: '配置方案' });
const reveal = (page: Parameters<typeof previewText>[0]) => page.getByRole('checkbox', { name: '显示密码' });

test('client schema previews, exports, reveals secrets and edits users and forwarding', async ({ page, browserName }) => {
  await page.goto('?schema=tuic-client');
  await waitReady(page);
  await expect(scheme(page)).toHaveValue('tuic-client');
  await expect(field(page, 'host')).toHaveCount(1, { timeout: 10000 });
  await expect(field(page, 'logLevel').locator('option')).toHaveText(['trace', 'debug', 'info', 'warn', 'error']);

  await field(page, 'host').fill('tuic.example.com');
  await expect(previewLines(page).filter({ hasText: 'skip_cert_verify' }).first()).toBeVisible();
  const skipLine = lineWith(page, 'skip_cert_verify');
  await expect(skipLine).toHaveAttribute('aria-label', /证书链和主机名验证/);
  await skipLine.hover();
  const tooltip = page.locator('[role="tooltip"]');
  await expect(tooltip).toBeVisible();
  await expect(tooltip).toContainText('证书链和主机名验证');
  await skipLine.focus();
  await page.keyboard.press('Escape');
  await expect(tooltip).toHaveCount(0);

  await field(page, 'format').selectOption('toml');
  expect(await previewText(page)).toContain('[tls]');
  expect(await previewText(page)).toContain('prefer-post-quantum = true');
  await field(page, 'format').selectOption('yaml');
  expect(await previewText(page)).toContain('prefer-post-quantum: true');
  expect(await previewText(page)).toContain('skip_cert_verify: false');
  expect(await page.locator('.preview-doc__line code .token.atrule').count()).toBeGreaterThan(0);
  await field(page, 'format').selectOption('json');

  let client = await output(page);
  expect(client.server).toBe('tuic.example.com:8443');
  expect(client.tls.skip_cert_verify).toBe(false);
  expect(client.security['prefer-post-quantum']).toBe(true);
  await field(page, 'preferPostQuantum').uncheck();
  await reveal(page).check();
  client = await output(page);
  expect(typeof client.password).toBe('string');

  await click(page, '复制配置');
  if (browserName === 'chromium') {
    const copied = JSON.parse(await page.evaluate(() => navigator.clipboard.readText()));
    expect(copied.password).toBe(client.password);
  }

  const pendingDownload = page.waitForEvent('download');
  await click(page, '下载配置');
  const download = await pendingDownload;
  expect(download.suggestedFilename()).toBe('client.json');
  const downloadPath = await download.path();
  expect(downloadPath).not.toBeNull();
  const downloaded = JSON.parse(readFileSync(downloadPath!, 'utf8'));
  expect(downloaded.password).toBe(client.password);
  expect(downloaded.security['prefer-post-quantum']).toBe(false);

  await reveal(page).uncheck();
  expect((await output(page)).password).toBe('••••••••');

  await click(page, '＋ 添加用户');
  await expect(field(page, 'users.1.uuid')).toBeFocused();
  await field(page, 'activeUser').selectOption('1');
  client = await output(page);
  expect(client.uuid).toBe(await field(page, 'users.1.uuid').inputValue());
  await page.getByRole('button', { name: '移除用户 1', exact: true }).click();
  await expect(field(page, 'users.0.uuid')).toBeFocused();
  expect((await output(page)).uuid).toBe(client.uuid);

  await field(page, 'port').fill('443');
  await field(page, 'host').fill('[2001:db8::1]');
  await field(page, 'sni').fill('tuic.example.com');
  client = await output(page);
  expect(client.server).toBe('[2001:db8::1]:443');
  expect(client.ip).toBe('2001:db8::1');

  await page.getByRole('region', { name: '日志', exact: true }).getByTestId('field-logLevel').selectOption('debug');
  await field(page, 'localAuth').check();
  await field(page, 'localUsername').fill('tester');
  await field(page, 'localPassword').fill('a " \\ # 中文');
  await page.getByRole('region', { name: '端口转发', exact: true }).getByRole('button', { name: '＋ 添加转发' }).click();
  await field(page, 'forwards.0.listen').fill('127.0.0.1:8080');
  await field(page, 'forwards.0.remote').fill('example.com:80');
  expect((await output(page)).local.tcp_forward[0].remote).toBe('example.com:80');
  await field(page, 'forwards.0.protocol').selectOption('udp');
  await field(page, 'forwards.0.timeout').fill('30');
  client = await output(page);
  expect(client.log_level).toBe('debug');
  expect(client.local.udp_forward[0].timeout).toBe('30s');
  await page.getByRole('region', { name: '连接参数', exact: true }).getByTestId('field-reconnect').uncheck();
  expect((await output(page)).reconnect_initial_backoff).toBeUndefined();
});

test('server schema previews TLS modes, backend and routing safely', async ({ page }) => {
  await page.goto('?schema=tuic-server');
  await waitReady(page);
  await field(page, 'hostname').fill('tuic.example.com');
  let server = await output(page);
  expect(server.server).toBe('[::]:8443');
  expect(Object.keys(server.users).length).toBe(1);
  expect(server.tls.certificate).toBe('/etc/tuic/fullchain.pem');
  expect(server.security['prefer-post-quantum']).toBe(true);
  await field(page, 'preferPostQuantum').uncheck();
  expect((await output(page)).security['prefer-post-quantum']).toBe(false);
  await expect(lineWith(page, '"certificate"')).toHaveAttribute('aria-label', /证书链文件路径/);
  await click(page, '＋ 添加用户');
  server = await output(page);
  expect(Object.keys(server.users).length).toBe(2);

  await field(page, 'tlsMode').selectOption('self');
  server = await output(page);
  expect(server.tls.self_sign).toBe(true);
  await field(page, 'tlsMode').selectOption('acme');
  await field(page, 'email').fill('admin@example.com');
  server = await output(page);
  expect(server.tls.auto_ssl).toBe(true);
  expect(server.tls.self_sign).toBeUndefined();
  await expect(lineWith(page, '"auto_ssl"')).toHaveAttribute('aria-label', /ACME/);
  await field(page, 'tlsMode').selectOption('certificate');
  server = await output(page);
  expect(server.data_dir).toBeUndefined();

  await page.getByRole('navigation', { name: '配置分区' }).getByRole('button', { name: 'QUIC 后端' }).click();
  await expect(page.locator('summary:focus')).toHaveCount(1);
  const fallbackNotice = page.getByText(/Quiche 选择 bbr3/);
  await expect(fallbackNotice).toBeHidden();
  await field(page, 'backendMode').selectOption('quiche');
  await expect(fallbackNotice).toBeVisible();
  server = await output(page);
  expect(server.backend.mode).toBe('quiche');
  expect(server.backend.quiche.max_concurrent_bi_streams).toBe(100);
  await section(page, 'QUIC 后端').click();
  await page.getByRole('navigation').getByRole('button', { name: 'DNS', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'DNS', exact: true })).toBeFocused();
  await field(page, 'dnsEnabled').check();
  await field(page, 'dnsMode').selectOption('custom');
  await expect(page.getByRole('heading', { name: '自定义 DNS 服务器' })).toBeVisible();
  await field(page, 'dnsServers.0.server').fill('tls://1.1.1.1#cloudflare-dns.com');
  server = await output(page);
  expect(server.dns.servers[0]).toBe('tls://1.1.1.1#cloudflare-dns.com');
  expect(server.outbound.default.type).toBe('direct');

  const injection = '<img src=x onerror=alert(1)> " \\ 中文';
  await field(page, 'dnsServers.0.server').fill(injection);
  await field(page, 'format').selectOption('yaml');
  expect(await previewText(page)).toContain(injection.slice(0, 27));
  await field(page, 'format').selectOption('toml');
  await expect(page.locator('#editor img')).toHaveCount(0);

  await page.setViewportSize({ width: 390, height: 844 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  await page.getByRole('combobox', { name: '主题' }).selectOption('mocha');
  await expect(page.locator('[data-theme]')).toHaveAttribute('data-theme', 'mocha');
  await checkLayout(page, { field: 'serverAuthTimeout', secret: 'users.0.password' });
});

for (const [schema, sections] of [
  ['tuic-server', ['安全', '日志', '连接参数', '出站', '访问控制（ACL）', '路由规则', 'DNS', 'GeoData', '管理 API', 'HTTP/3 伪装']],
  ['tuic-client', ['安全', '日志', '连接参数', '实验选项', '端口转发']],
] as const) {
  test(`${schema} settings have separate sections on desktop and mobile`, async ({ page }) => {
    await page.goto(`?schema=${schema}`);
    await waitReady(page);
    const users = page.getByRole('region', { name: '用户认证' });
    await expect(page.getByRole('group', { name: '配置预览类型' })).toHaveCount(0);
    await expect(users.getByRole('heading')).toHaveCount(1);
    await expect(users.getByText('用户 1', { exact: true }).first()).toBeVisible();
    for (const name of sections) {
      const region = page.getByRole('region', { name, exact: true });
      await expect(region.getByRole('heading', { name, exact: true })).toBeVisible();
      await expect(page.getByRole('navigation').getByRole('button', { name, exact: true })).toBeVisible();
    }
    await page.setViewportSize({ width: 390, height: 844 });
    const picker = page.getByRole('combobox', { name: '配置分区' });
    for (const label of sections) {
      await picker.selectOption({ label });
      await expect(page.getByRole('heading', { name: label, exact: true })).toBeFocused();
    }
  });
}

test('URL state survives schema switching without persisting input', async ({ page }) => {
  await page.goto('?schema=tuic-client&retained=yes#query-state');
  await waitReady(page);
  await field(page, 'host').fill('example.com');
  await reveal(page).check();
  await scheme(page).selectOption('tuic-server');
  await expect(reveal(page)).not.toBeChecked();
  expect(new URL(page.url()).searchParams.get('schema')).toBe('tuic-server');
  expect(new URL(page.url()).searchParams.get('retained')).toBe('yes');
  expect(new URL(page.url()).hash).toBe('#query-state');
  await expect(field(page, 'mode')).toHaveCount(0);
  await expect(field(page, 'hostname')).toHaveValue('');

  await page.reload();
  await waitReady(page);
  await expect(scheme(page)).toHaveValue('tuic-server');
  await expect(field(page, 'hostname')).toHaveValue('');
  expect(await page.evaluate(() => localStorage.length === 0 || !Object.keys(localStorage).some(key => /editor|password|uuid/.test(key)))).toBe(true);
});

test('switches interface and product locale through the URL', async ({ page }) => {
  await page.goto('?schema=tuic-server');
  await waitReady(page);
  await page.locator('#editor-language').selectOption('en');
  await page.waitForURL(/lang=en/);
  await waitReady(page);
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await expect(page.getByRole('checkbox', { name: 'Reveal passwords' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Server configuration editor' })).toBeVisible();
  expect(new URL(page.url()).searchParams.get('schema')).toBe('tuic-server');
  expect(await page.evaluate(() => !Object.keys(localStorage).some(key => /editor|password|uuid/.test(key)))).toBe(true);

  await page.locator('#editor-language').selectOption('zh-CN');
  await page.waitForURL(/lang=zh-CN/);
  await waitReady(page);
  await expect(page.locator('html')).toHaveAttribute('lang', 'zh-CN');
  await expect(page.getByRole('heading', { name: '服务端配置文件编辑器' })).toBeVisible();
});

test('clash-rs schema previews proxies, proxy groups and rules', async ({ page }) => {
	await page.goto('?schema=clash-rs');
	await waitReady(page);
	await expect(scheme(page)).toHaveValue('clash-rs');
	await expect(field(page, 'proxies.0.server')).toHaveCount(1, { timeout: 10000 });

	await field(page, 'proxies.0.server').fill('proxy.example.com');
	await field(page, 'proxies.0.password').fill('proxy-secret');
	let config = await output(page);
	expect(config.proxies[0]).toMatchObject({ name: 'proxy', type: 'ss', server: 'proxy.example.com', port: 443 });
	expect(config.proxies[0].password).toBe('••••••••');
	expect(config.rules).toEqual(['MATCH,Proxy']);
	expect(config['proxy-groups'][0]).toMatchObject({ name: 'Proxy', type: 'select' });
	expect(config['proxy-groups'][0].proxies).toBeUndefined();

	await page.getByRole('region', { name: '代理组', exact: true }).getByRole('button', { name: '＋ 添加成员' }).click();
	await field(page, 'groupMembers.0.proxy').fill('proxy');
	config = await output(page);
	expect(config['proxy-groups'][0].proxies).toEqual(['proxy']);

	await field(page, 'proxies.0.type').selectOption('anytls');
	await field(page, 'proxies.0.idleTimeout').fill('300');
	expect((await output(page)).proxies[0]['idle-session-timeout']).toBe(300);
	await field(page, 'proxies.0.type').selectOption('trojan');
	await field(page, 'proxies.0.sni').fill('example.com');
	config = await output(page);
	expect(config.proxies[0]).toMatchObject({ type: 'trojan', server: 'proxy.example.com', sni: 'example.com' });
	expect(config.proxies[0]['idle-session-timeout']).toBeUndefined();
	expect(config.proxies[0].cipher).toBeUndefined();
	expect(config.proxies[0].udp).toBe(true);

	await field(page, 'dnsEnable').check();
	await field(page, 'orderedFallback').check();
	expect((await output(page)).dns['fallback-filter']).toEqual({ rules: ['MATCH,nameserver'] });
	await field(page, 'orderedFallback').uncheck();
	expect((await output(page)).dns['fallback-filter']).toEqual({ geoip: true, 'geoip-code': 'CN' });

	await section(page, 'TUN 与透明代理').click();
	await field(page, 'tunEnable').check();
	await field(page, 'tunAutoRoute').check();
	await field(page, 'tunStrictRoute').check();
	expect((await output(page)).tun['strict-route']).toBe(true);
	await field(page, 'tunAutoRoute').uncheck();
	expect((await output(page)).tun['strict-route']).toBeUndefined();

	await field(page, 'format').selectOption('yaml');
	const yaml = await previewText(page);
	expect(yaml).toContain('proxy-groups:');
	expect(yaml).toContain('rules:');
	await expect(lineWith(page, 'proxy-groups:')).toHaveAttribute('aria-label', /代理组/);
});

test('a pending copy belongs to the schema that started it', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'clipboard', { value: {
      writeText: () => new Promise<void>(resolve => {
        window.addEventListener('finish-copy', () => resolve(), { once: true });
      }),
    } });
  });
  await page.goto('?schema=tuic-client');
  await waitReady(page);
  await field(page, 'host').fill('example.com');
  const copy = page.getByRole('button', { name: '复制配置', exact: true });
  await copy.click();
  await expect(copy).toHaveAttribute('aria-busy', 'true');
  await scheme(page).selectOption('tuic-server');
  await expect(scheme(page)).toHaveValue('tuic-server');
  await page.evaluate(() => window.dispatchEvent(new Event('finish-copy')));
  await expect(copy).toHaveAttribute('aria-busy', 'false');
  await expect(page.getByTestId('status-bar')).toBeEmpty();
});

for (const side of ['client', 'server']) {
  test(`TUIC ${side} preserves congestion control and windows across backend switches`, async ({ page }) => {
    await page.goto(`?schema=tuic-${side}`);
    await waitReady(page);
    await field(page, side === 'client' ? 'host' : 'hostname').fill('tuic.example.com');
    await section(page, 'QUIC 后端').click();
    const defaults = (await output(page)).backend;
    expect(defaults).toMatchObject({ mode: 'quinn', send_window: 20971520, receive_window: 8388608 });
    expect(defaults.quinn.send_window).toBeUndefined();
    expect(defaults.quinn.receive_window).toBeUndefined();
    await field(page, 'sendWindow').fill('4194304');
    await field(page, 'receiveWindow').fill('4294967296');
    await expect(page.getByRole('button', { name: '复制配置', exact: true })).toBeDisabled();
    await field(page, 'receiveWindow').fill('65536');
    expect(defaults.quinn.congestion_control.controller).toBe('bbr');
    await field(page, side === 'client' ? 'clientController' : 'controller').selectOption('bbr3-lfn');
    for (const mode of ['quiche', 'quinn']) {
      await field(page, 'backendMode').selectOption(mode);
      const { backend } = await output(page);
      expect(backend).toMatchObject({ mode, send_window: 4194304, receive_window: 65536 });
      expect(backend[mode].congestion_control.controller).toBe('bbr3-lfn');
      await expect(page.getByText(/Quiche 选择 .*bbr3-lfn/)).toBeVisible({ visible: mode === 'quiche' });
      expect(backend[mode].send_window).toBeUndefined();
      expect(backend[mode].receive_window).toBeUndefined();
      expect(backend[mode === 'quiche' ? 'quinn' : 'quiche']).toBeUndefined();
    }
  });
}

test('TUIC controls omit inactive settings from exports', async ({ page }) => {
  await page.goto('?schema=tuic-client');
  await waitReady(page);
  await field(page, 'host').fill('tuic.example.com');
  await field(page, 'disableHeartbeat').check();
  await expect(field(page, 'clientHeartbeat')).not.toBeVisible();
  await field(page, 'maxIdleTime').fill('0');
  await expect(field(page, 'silentIdlePadding')).toBeChecked();
  await field(page, 'idlePaddingThreshold').fill('12');
  await field(page, 'zeroRtt').check();
  await field(page, 'earlyAuth').check();
  const client = await output(page);
  expect(client.heartbeat).toBeUndefined();
  expect(client.experimental).toMatchObject({
    disable_heartbeat: true, max_idle_time: '0s', idle_padding_threshold: '12s',
    early_auth: true, handshake_buffer: true, fast_handshake_recovery: true,
  });
  await field(page, 'zeroRtt').uncheck();
  expect((await output(page)).experimental.early_auth).toBeUndefined();
  await section(page, 'QUIC 后端').click();
  await field(page, 'backendMode').selectOption('quiche');
  await expect(field(page, 'silentIdlePadding')).toBeHidden();
  const quiche = await output(page);
  expect(quiche.experimental).toEqual({ disable_heartbeat: true });
  expect(quiche.backend.quiche.max_idle_time).toEqual('0s');

  await page.goto('?schema=tuic-server');
  await waitReady(page);
  await field(page, 'hostname').fill('tuic.example.com');
  await field(page, 'zeroRtt').check();
  await field(page, 'earlyAuth').check();
  await field(page, 'handshakeCopy').check();
  await field(page, 'handshakeCopyDelay').fill('0');
  const server = await output(page);
  expect(server.security).toMatchObject({ drop_loopback: true, drop_private: true });
  expect(server.experimental.handshake_copy_delay).toBe('0ms');
  await field(page, 'earlyAuth').uncheck();
  expect((await output(page)).experimental.handshake_copy).toBeUndefined();
  await field(page, 'zeroRtt').uncheck();
  expect((await output(page)).experimental).toBeUndefined();
});

test('inactive pane buttons stay visible in every theme', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('?schema=tuic-server');
  await waitReady(page);
  const picker = page.locator('#editor-theme');
  const inactive = page.locator('.pane-switch button[aria-pressed="false"]');
  for (const theme of await picker.locator('option').evaluateAll(items => items.map(item => (item as HTMLOptionElement).value))) {
    await picker.selectOption(theme);
    for (let i = 0; i < 2; i++) {
      await expect(inactive).toBeVisible();
      await expect.poll(() => inactive.evaluate(button => {
        const style = getComputedStyle(button);
        const background = getComputedStyle(button.closest('.shell')!).backgroundColor;
        return style.backgroundColor !== 'rgba(0, 0, 0, 0)' &&
          style.backgroundColor !== background && style.borderColor !== background;
      })).toBe(true);
      await inactive.click();
    }
  }
});
