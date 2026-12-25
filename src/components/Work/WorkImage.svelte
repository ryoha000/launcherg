<script lang='ts'>
  interface Props {
    name: string
    sources: string[]
    onLandscape: (value: boolean) => void
  }

  const { name, sources, onLandscape }: Props = $props()
  let failed = $state<string[]>([])
  const src = $derived(sources.find(url => !failed.includes(url)))
</script>

{#if src}
  <img
    alt={name}
    {src}
    onload={({ currentTarget }) => {
      if (currentTarget instanceof HTMLImageElement)
        onLandscape(currentTarget.naturalWidth > currentTarget.naturalHeight)
    }}
    onerror={({ currentTarget }) => failed.push(currentTarget.getAttribute('src') ?? '')}
    class='mx-auto block h-auto max-w-full w-auto self-center object-contain'
  />
{:else}
  <div class='min-h-48 w-full flex flex-col items-center justify-center gap-3 border border-border-primary rounded-lg bg-bg-secondary p-8 text-text-tertiary'>
    <div class='i-material-symbols-sports-esports-outline-rounded h-12 w-12'></div>
    <span class='text-body2'>ゲーム画像はありません</span>
  </div>
{/if}
