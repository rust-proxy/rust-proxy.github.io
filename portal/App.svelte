<script>
  import { onMount } from 'svelte';
  import Layers from '@lucide/svelte/icons/layers';
  import ArrowUpRight from '@lucide/svelte/icons/arrow-up-right';
  import Languages from '@lucide/svelte/icons/languages';
  import BookOpen from '@lucide/svelte/icons/book-open';
  import Sliders from '@lucide/svelte/icons/sliders-horizontal';
  import Wind from '@lucide/svelte/icons/wind';
  import Notebook from '@lucide/svelte/icons/notebook-pen';
  import Card from './ui/Card.svelte';
  import Button from './ui/Button.svelte';

  let interactive = $state(false);
  let english = $state(false);
  onMount(() => {
    interactive = true;
    const languages = navigator.languages?.length ? navigator.languages : [navigator.language];
    english = languages.map(lang => lang.split('-')[0].toLowerCase())
      .find(lang => lang === 'zh' || lang === 'en') === 'en';
  });
  const title = $derived(english ? 'rust-proxy Docs' : 'rust-proxy 文档');
  $effect(() => {
    document.documentElement.lang = english ? 'en' : 'zh-CN';
    document.title = title;
  });

  const projects = $derived([
    { icon: BookOpen, color: 'blue', href: '/tuic/', name: 'TUIC',
      description: english ? 'User Guide (Simplified Chinese only)' : '用户手册' },
    { icon: Sliders, color: 'violet', href: '/config-studio/', name: english ? 'Config Studio' : '配置工作室',
      description: english ? 'Generate config files locally in your browser' : '在浏览器中本地生成配置文件' },
    { icon: Wind, color: 'teal', href: english ? '/wind/en/' : '/wind/zh/', name: 'Wind',
      description: english ? 'Proxy framework guides, architecture and protocols' : '代理框架使用指南、架构文档与协议规范' },
    { icon: Notebook, color: 'orange', href: '/blog/', name: english ? 'Engineering Blog' : '开发博客',
      description: english ? 'Experiments and engineering notes (in Simplified Chinese)' : '实验记录、性能测量与实现取舍' },
  ]);
</script>

<header class="border-b">
  <div class="wrap flex h-18 items-center justify-between">
    <div class="flex items-center gap-2.5 text-xl font-bold tracking-tight">
      <span class="grid size-9 place-items-center rounded-xl bg-primary text-white"><Layers aria-hidden="true" size={22} /></span>
      rust-proxy
    </div>
    <div class="flex items-center gap-2">
      {#if interactive}
        <Button variant="ghost" onclick={() => english = !english}>
          <Languages size={17} aria-hidden="true" />
          <span lang={english ? 'zh-CN' : 'en'}>{english ? '中文' : 'English'}</span>
        </Button>
      {/if}
      <Button href="https://github.com/rust-proxy">GitHub <ArrowUpRight size={15} aria-hidden="true" /></Button>
    </div>
  </div>
</header>

<main class="wrap">
  <div class="hero">
    <svg viewBox="0 0 560 240" aria-hidden="true">
      <defs>
        <linearGradient id="wave">
          <stop stop-color="#3285ff" stop-opacity="0" />
          <stop offset=".25" stop-color="#3285ff" />
          <stop offset=".6" stop-color="#7354ed" />
          <stop offset=".88" stop-color="#36bacc" />
          <stop offset="1" stop-color="#36bacc" stop-opacity="0" />
        </linearGradient>
      </defs>
      <g fill="none" stroke="url(#wave)" stroke-width="1.3">
        {#each Array(25) as _, i}
          <path d={`M0 ${132+i*2} C150 ${145-i*3} 145 ${-115+i*12} 290 ${105+i*3} S440 ${110-i*7} 560 ${55+i*4}`} />
        {/each}
      </g>
    </svg>
    <h1>{title}</h1>
    <p>{english ? 'User guides, configuration tools and engineering notes' : '用户手册、配置工具与开发记录'}</p>
  </div>
  <div class="grid gap-4 md:grid-cols-2">
    {#each projects as project (project.color)}
      <Card href={project.href} class="project">
        <span class="icon" data-color={project.color}><project.icon size={25} strokeWidth={1.8} aria-hidden="true" /></span>
        <span class="flex-1">
          <strong class="block text-xl font-semibold tracking-tight">{project.name}</strong>
          <span class="mt-1.5 block text-sm leading-relaxed text-secondary">{project.description}</span>
        </span>
        <ArrowUpRight aria-hidden="true" class="size-5 text-secondary transition-transform group-hover/card:-translate-y-0.5 group-hover/card:translate-x-0.5" />
      </Card>
    {/each}
  </div>
</main>
