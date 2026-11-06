<script lang='ts'>
  interface Props {
    name: string
    src: string
  }

  const { name, src }: Props = $props()
  let failed = $state(false)
  $effect(() => {
    if (src)
      failed = false
  })
</script>

{#if src && !failed}
  <img alt={name} {src} onerror={() => failed = true} class='w-full object-contain' />
{:else}
  <div class='min-h-48 w-full flex flex-col items-center justify-center gap-3 border border-border-primary rounded-lg bg-bg-secondary p-8 text-text-tertiary'>
    <div class='i-material-symbols-sports-esports-outline-rounded h-12 w-12'></div>
    <span class='text-body2'>ゲーム画像はありません</span>
  </div>
{/if}
