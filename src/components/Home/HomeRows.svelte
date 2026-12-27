<script lang='ts'>
  import type { SidebarWorkItem } from '@/store/sidebarWorks'
  import { toStore } from 'svelte/store'
  import Button from '@/components/UI/Button.svelte'
  import { initialImportKey } from '@/lib/data/queries/workList'
  import { useLaunchWorkMutation, usePlayableWorkIds } from '@/lib/data/queries/workLnk'
  import HomeCover from './HomeCover.svelte'
  import { fitCovers, homeCandidates, rowCounts } from './homeRows'

  const { works }: { works: SidebarWorkItem[] } = $props()
  let width = $state(0)
  const count = $derived(rowCounts(width))
  const candidates = $derived(homeCandidates(works, localStorage.getItem(initialImportKey) ?? ''))
  const playable = usePlayableWorkIds(toStore(() => candidates.played.map(work => work.id)))
  const launch = useLaunchWorkMutation()
  const played = $derived(candidates.played.filter(work => $playable.includes(work.id)).slice(0, count.played))
  const added = $derived(candidates.added.filter(work => !played.includes(work)).slice(0, count.added))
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
</div>
