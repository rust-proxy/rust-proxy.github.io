<!-- Adapted from shadcn-svelte Card (MIT), with a single full-card link. -->
<script>
  import { clsx } from 'clsx';

  let { class: className, children, href } = $props();
</script>

<a data-slot="card" {href} class={clsx(
  'group/card flex items-center gap-5 rounded-2xl border bg-card p-6 shadow-xs transition hover:border-primary hover:shadow-md',
  className
)}>
  {@render children()}
</a>
