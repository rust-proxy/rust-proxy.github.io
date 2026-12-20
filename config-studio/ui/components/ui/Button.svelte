<!-- Adapted from shadcn-svelte (MIT). See styles/primitives.css. -->
<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements';

  let { variant = 'outline', type = 'button', children, ...rest }: HTMLButtonAttributes & { variant?: 'default' | 'outline' | 'ghost' | 'destructive' } = $props();
</script>

<button data-slot="button" {type} data-variant={variant} {...rest}>{@render children?.()}</button>
