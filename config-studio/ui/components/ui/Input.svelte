<!-- Adapted from shadcn-svelte (MIT). See styles/primitives.css. -->
<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';

  let { value = $bindable(), ...rest }: HTMLInputAttributes = $props();
</script>

<input data-slot="input" bind:value {...rest} />
