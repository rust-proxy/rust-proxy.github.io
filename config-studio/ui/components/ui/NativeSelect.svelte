<!-- Adapted from shadcn-svelte (MIT). See styles/primitives.css. -->
<script lang="ts">
  import type { HTMLSelectAttributes } from 'svelte/elements';

  let { value, children, ...rest }: HTMLSelectAttributes = $props();
</script>

<select data-slot="native-select" {value} {...rest}>{@render children?.()}</select>
