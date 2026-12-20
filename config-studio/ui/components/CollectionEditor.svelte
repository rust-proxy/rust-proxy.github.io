<script lang="ts">
  import Button from './ui/Button.svelte';
  import { tick } from 'svelte';
  import { m } from '../paraglide/messages';
  import CollectionRow from './CollectionRow.svelte';
  import FieldControl from './FieldControl.svelte';
  import { useSession } from '../state/context';
  import type { CollectionView } from '../types';

  let { collection, showHeading = true }: { collection: CollectionView; showHeading?: boolean } = $props();
  const session = useSession();
  let root: HTMLDivElement;

  let focusRevision = 0;

  function focusRow(id: string) {
    const row = Array.from(root.querySelectorAll<HTMLElement>('[data-row]')).find(element => element.dataset.row === id);
    row?.querySelector<HTMLElement>('.field:not([hidden]) input, .field:not([hidden]) select')?.focus();
  }

  async function add() {
    const revision = ++focusRevision;
    if (!session.dispatch({ type: 'add', collection: collection.name })) return;
    await tick();
    if (revision !== focusRevision || !root?.isConnected) return;
    const added = collection.rows.at(-1);
    if (added?.visible) focusRow(added.id);
  }

  async function remove(id: string) {
    const revision = ++focusRevision;
    const index = collection.rows.filter(row => row.visible).findIndex(row => row.id === id);
    if (!session.dispatch({ type: 'remove', collection: collection.name, id })) return;
    await tick();
    if (revision !== focusRevision || !root?.isConnected) return;
    const remaining = collection.rows.filter(row => row.visible);
    const target = remaining[Math.min(index, remaining.length - 1)];
    if (target) focusRow(target.id);
    else root.querySelector<HTMLButtonElement>('.collection__add')?.focus();
  }
</script>

<div class="collection" hidden={!collection.visible} bind:this={root}>
  <div class="collection__heading">
    {#if showHeading}<h3>{collection.label}</h3>{/if}
    <span>{m.collection_item_count({ count: collection.rows.filter(row => row.visible).length })}</span>
  </div>
  {#each collection.rows as row (row.id)}
    <CollectionRow {collection} {row} onremove={remove} />
  {/each}
  {#if collection.editable}<Button class="collection__add" onclick={add}>{collection.add_label}</Button>{/if}
  {#if collection.selector}<FieldControl field={collection.selector} />{/if}
  {#if collection.hint}<p class="field-hint">{collection.hint}</p>{/if}
</div>

<style>
  .collection { margin-top: 22px; }
  .collection__heading { display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px; }
  .collection__heading h3 { margin: 0; font-size: 13px; }
  .collection__heading > span { font-size: 11px; color: var(--color-text-muted); }
  .collection :global(.collection__add) {
    width: 100%;
    border-style: dashed;
    font-size: 12px;
    margin-bottom: 16px;
    color: var(--color-accent);
  }
</style>
