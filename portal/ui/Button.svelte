<!-- Adapted from shadcn-svelte Button (MIT). -->
<script>
  import { tv } from 'tailwind-variants/lite';

  const button = tv({
    base: 'inline-flex items-center justify-center gap-2 rounded-lg text-sm font-medium transition-colors hover:bg-muted',
    variants: {
      variant: { outline: 'border bg-card shadow-xs', ghost: 'bg-transparent' },
      size: { default: 'h-9 px-3', icon: 'size-9' },
    },
  });
  let { children, href = undefined, variant = 'outline', size = 'default', ...props } = $props();
</script>

{#if href}
  <a data-slot="button" {href} class={button({ variant, size })} {...props}>{@render children()}</a>
{:else}
  <button data-slot="button" type="button" class={button({ variant, size })} {...props}>{@render children()}</button>
{/if}
