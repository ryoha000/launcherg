<script lang='ts'>
  import type { RecommendationReason } from '@/lib/ratings'
  import type { SidebarWorkItem } from '@/store/sidebarWorks'
  import { goto } from '@mateothegreat/svelte5-router'
  import { toStore } from 'svelte/store'
  import RecommendationInfo from '@/components/RecommendationInfo.svelte'
  import Button from '@/components/UI/Button.svelte'
  import { initialImportKey } from '@/lib/data/queries/workList'
  import { useLaunchWorkMutation, usePlayableWorkIds } from '@/lib/data/queries/workLnk'
  import { recommendationHref, recommendations } from '@/store/recommendations'
  import HomeCover from './HomeCover.svelte'
  import { fitCovers, homeCandidates, homeRecommendations, rowCounts } from './homeRows'

  const { works }: { works: SidebarWorkItem[] } = $props()
  let width = $state(0)
  const count = $derived(rowCounts(width))
  const candidates = $derived(homeCandidates(works, localStorage.getItem(initialImportKey) ?? ''))
  const playable = usePlayableWorkIds(toStore(() => candidates.played.map(work => work.id)))
  const launch = useLaunchWorkMutation()
  const played = $derived(candidates.played.filter(work => $playable.includes(work.id)).slice(0, count.played))
  const added = $derived(candidates.added.filter(work => !played.includes(work)).slice(0, count.added))
  const picks = $derived(homeRecommendations($recommendations?.picks ?? [], added, count.added))

  function showRecommendations(reason?: RecommendationReason) {
    goto(recommendationHref(reason?.kind, reason?.key))
  }
</script>

{#snippet row(label: string, items: SidebarWorkItem[], resume: boolean)}
  {#if width > 0 && items.length}
    <section aria-label={label} class='mb-6'>
      <h2 class='mb-2.5 text-(h3 text-primary) font-semibold'>{label}</h2>
      <div class='flex gap-3'>
        {#each fitCovers(items, width, resume ? 144 : 112) as card (card.work.id)}
          <div style:width='{card.width}px' class='min-w-0'>
            <HomeCover work={card.work} height={card.height} played={resume} />
            {#if resume}
              <Button
                variant='success' small appendClass='mt-1.5 w-full justify-center px-0! gap-1!'
                text={card.width >= 68 ? 'プレイ' : ''} leftIcon='i-material-symbols-play-arrow-rounded'
                ariaLabel={`${card.work.title}をプレイ`} disabled={$launch.isPending}
                onclick={() => $launch.mutate({ workId: card.work.id, runAs: 'default' })}
              />
            {/if}
          </div>
        {/each}
      </div>
    </section>
  {/if}
{/snippet}

<div bind:clientWidth={width}>
  {@render row('続きから遊ぶ', played, true)}
  {@render row('最近追加したゲーム', added, false)}
  {#if $recommendations && picks.length && width}
    <section class='mb-6'>
      <div class='mb-2 flex flex-wrap items-center gap-x-1'>
        <h2 class='text-(h3 text-primary) font-semibold'>あなたの好みに合いそうなゲーム</h2>
        <RecommendationInfo threshold={$recommendations.threshold} />
        <button class='flex shrink-0 items-center rounded bg-transparent px-1 py-1 text-sm text-[#81ddbe] hover:underline focus-visible:ring-2' onclick={() => showRecommendations()}>
          すべて見る<span class='i-material-symbols-chevron-right-rounded h-4 w-4'></span>
        </button>
      </div>
      <div class='flex gap-3'>
        {#each picks as { work, reason } (work.id)}
          <div class='min-w-0' style:width={`${(width - 12 * (count.added - 1)) / count.added}px`}>
            <HomeCover {work} height={112} />
            <button class='mt-1.5 block w-full truncate rounded bg-transparent text-(center body2 text-secondary) hover:text-[#81ddbe] hover:underline focus-visible:ring-2'
                    title={`${reason.label}のおすすめを見る`} onclick={() => showRecommendations(reason)}>{reason.label}</button>
          </div>
        {/each}
      </div>
    </section>
  {/if}
</div>
