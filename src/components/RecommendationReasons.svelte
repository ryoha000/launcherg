<script lang='ts'>
  import type { Recommendation, RecommendationReason } from '@/lib/ratings'
  import { onMount } from 'svelte'
  import ButtonIcon from '@/components/UI/ButtonIcon.svelte'

  const { pick, onselect, onclose }: {
    pick: Recommendation
    onselect: (reason: RecommendationReason) => void
    onclose: () => void
  } = $props()

  // 同じ1作品がシリーズ・脚本・ブランドの根拠になっても点数は一度だけ見せる。
  const firstForRating = $derived.by(() => {
    const first = new Map<number, string>()
    for (const reason of pick.matches) {
      if (reason.count === 1 && !first.has(reason.ratings[0].id))
        first.set(reason.ratings[0].id, reason.key)
    }
    return first
  })

  let dialog: HTMLDialogElement
  onMount(() => dialog.showModal())

  // closedby="any" は背景上のサイドボタンでも閉じてしまい、履歴が二重に移動する。
  function closeOnBackdrop(event: MouseEvent) {
    if (event.button !== 0 || event.target !== dialog)
      return
    const rect = dialog.getBoundingClientRect()
    if (event.clientX < rect.left || event.clientX > rect.right || event.clientY < rect.top || event.clientY > rect.bottom)
      dialog.close()
  }
</script>

<dialog bind:this={dialog} {onclose} onclick={closeOnBackdrop} aria-labelledby='reason-title' class='text-text-primary'>
  <header class='flex items-start justify-between gap-3'>
    <div>
      <p class='mb-1 text-xs text-text-secondary'>おすすめの理由</p>
      <h2 id='reason-title' class='break-all text-base font-semibold'>{pick.work.title}</h2>
      {#if pick.score}
        <p class='mt-1 text-sm text-text-secondary'>批評空間の中央値 {pick.score.median}点 · {pick.score.votes.toLocaleString()}票</p>
      {/if}
    </div>
    <ButtonIcon icon='i-material-symbols-close-rounded' variant='invisible' ariaLabel='閉じる' onclick={() => dialog.close()} />
  </header>
  <div class='mt-4'>
    {#each pick.matches as reason (reason.key)}
      <button class='reason' title={`${reason.label}のおすすめを見る`} onclick={() => onselect(reason)}>
        <span class='flex-1 break-all'>{reason.kind === '好きな作品に似ている' ? `「${reason.ratings[0].title}」に似ている` : reason.label}</span>
        {#if reason.count > 1 || (reason.count === 1 && firstForRating.get(reason.ratings[0].id) === reason.key)}
          <span class='shrink-0 text-xs text-text-secondary'>
            {reason.count === 1 ? `あなたの評価 ${reason.average}点` : `${reason.count}本の平均 ${reason.average}点`}
          </span>
        {/if}
        <span class='i-material-symbols-chevron-right-rounded h-4 w-4 shrink-0'></span>
      </button>
    {/each}
  </div>
  {#if pick.sharedPovs?.length}
    <details class='mt-3 text-sm text-text-secondary'>
      <summary class='cursor-pointer'>似ている作品と共通のPOV（{pick.sharedPovs.length}件）</summary>
      <p class='mt-2 leading-relaxed'>{pick.sharedPovs.join('、')}</p>
    </details>
  {/if}
</dialog>

<style>
  dialog { width:min(480px,92%);max-height:88vh;margin:auto;padding:22px 24px;border:1px solid #414c58;border-radius:12px;background:#222830;box-shadow:0 16px 50px #0005; }
  dialog::backdrop { background:#080d14a8; }
  .reason { display:flex;align-items:center;text-align:left;width:100%;gap:10px;padding:12px 0;background:transparent;color:#81ddbe;font-size:14px;border-top:1px solid #39434e; }
  .reason:hover { color:#b7f5df; }
  .reason:focus-visible { outline:2px solid #81ddbe; }
</style>
