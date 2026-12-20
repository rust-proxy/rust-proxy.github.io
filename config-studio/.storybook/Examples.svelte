<script>
  import { THEMES } from '../ui/state/theme.svelte';
  import Button from '../ui/components/ui/Button.svelte';
  import PreviewDocument from '../ui/components/PreviewDocument.svelte';
  import FieldHarness from '../ui/testing/FieldHarness.svelte';
  import CollectionHarness from '../ui/testing/CollectionHarness.svelte';

  let { example, theme } = $props();
  let preview = $state(false);
</script>

{#each THEMES.filter(item => !theme || item.id === theme) as item (item.id)}
  <section class="shell" data-theme={item.id}>
    <strong>{item.id}</strong>
    {#if example === 'buttons'}
      <div>
        <Button aria-pressed={!preview} onclick={() => preview = false}>编辑配置</Button>
        <Button aria-pressed={preview} onclick={() => preview = true}>预览与导出</Button>
        <Button disabled>下载</Button>
      </div>
    {:else if example === 'preview'}
      <PreviewDocument format="toml" lines={[
        { text: 'password = "••••••"', description: '已隐藏密码' },
        { text: 'port = <placeholder>', description: '请输入端口' },
      ]} />
    {:else if example === 'collection'}
      <CollectionHarness name="users" />
    {:else}
      <FieldHarness schema="tuic-client" path={example} />
    {/if}
  </section>
{/each}

<style>
  section { padding: 24px; color: var(--color-text); background: var(--color-bg); }
  strong { display: block; margin-bottom: 12px; }
  div { display: flex; flex-wrap: wrap; gap: 10px; }
</style>
