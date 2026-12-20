<script lang="ts">
  import Button from './ui/Button.svelte';
  import Copy from '@lucide/svelte/icons/copy';
  import Download from '@lucide/svelte/icons/download';
  import { m } from '../paraglide/messages';
  import { download } from '../lib/dom';
  import { useSession } from '../state/context';

  const session = useSession();
  function save() {
    try {
      const file = session.export();
      download(file.text, file.filename);
      session.report(m.export_downloaded({ filename: file.filename }));
    } catch { session.report(m.export_download_failed()); }
  }
</script>

<div class="export-actions">
  <Button disabled={!session.valid || session.copying} aria-busy={session.copying} onclick={() => session.copy(text => navigator.clipboard.writeText(text))}><Copy size={15} aria-hidden="true" />{m.export_copy()}</Button>
  <Button variant="default" disabled={!session.valid} onclick={save}><Download size={15} aria-hidden="true" />{m.export_download()}</Button>
</div>

<style>
  .export-actions { display: flex; gap: 10px; padding: 12px 16px; border-top: 1px solid var(--color-border); }
  .export-actions :global(button) { flex: 1; font-size: 12px; }
</style>
