<script lang='ts'>
  interface Props {
    name: string
    sources: string[]
    aspectRatio?: number
  }

  const { name, sources, aspectRatio }: Props = $props()
  let failed = $state<string[]>([])
  const src = $derived(sources.find(url => !failed.includes(url)))
</script>

<div class='relative w-full self-center' class:h-48={!aspectRatio} style:aspect-ratio={aspectRatio}>
  {#if src}
    <img
      alt={name}
      {src}
      onerror={({ currentTarget }) => failed.push(currentTarget.getAttribute('src') ?? '')}
      class='absolute inset-0 h-full w-full object-contain'
    />
  {:else}
    <div class='absolute inset-0 flex flex-col items-center justify-center gap-3 border border-border-primary rounded-lg bg-bg-secondary p-4 text-text-tertiary'>
      <div class='i-material-symbols-sports-esports-outline-rounded h-12 w-12'></div>
      <span class='text-body2'>ゲーム画像はありません</span>
    </div>
  {/if}
</div>
