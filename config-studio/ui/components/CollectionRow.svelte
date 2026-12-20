<script lang="ts">
  import Button from './ui/Button.svelte';
  import Trash from '@lucide/svelte/icons/trash';
  import Dices from '@lucide/svelte/icons/dices';
  import { m } from '../paraglide/messages';
  import FieldControl from './FieldControl.svelte';
  import { useSession } from '../state/context';
  import type { CollectionView, RowView } from '../types';

  let { collection, row, onremove }: { collection: CollectionView; row: RowView; onremove: (id: string) => void } = $props();
  const session = useSession();
</script>

<div class="collection-row" hidden={!row.visible} data-row={row.id}>
  <div class="collection-row__title">
    <strong>{collection.label} {row.number}</strong>
    <div class="collection-row__actions">
      {#if collection.generated}<Button onclick={() => session.dispatch({ type: 'generate-row', collection: collection.name, id: row.id })}><Dices size={15} aria-hidden="true" />{collection.generate_label}</Button>{/if}
      {#if collection.removable}<Button variant="destructive" aria-label={m.row_remove_aria({ label: collection.label, number: row.number })} onclick={() => onremove(row.id)}><Trash size={15} aria-hidden="true" />{m.row_remove()}</Button>{/if}
    </div>
  </div>
  <div class="field-list">
    {#each row.fields as field (field.key)}<FieldControl {field} row={{ collection: collection.name, id: row.id }} />{/each}
  </div>
</div>

<style>
  .collection-row {
    border: 1px solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-surface-raised);
    padding: 16px;
    margin-bottom: 12px;
  }
  .collection-row__title {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    border-bottom: 1px solid var(--color-border);
    padding-bottom: 12px;
    margin-bottom: 16px;
  }
  .collection-row__title strong { font-size: 12px; }
  .collection-row__actions { display: flex; flex-wrap: wrap; gap: 6px; }
  .collection-row__actions :global(button) { font-size: 11px; min-height: 32px; padding: 5px 10px; }
  @media (max-width: 480px) {
    .collection-row { padding: 12px; }
  }
</style>
