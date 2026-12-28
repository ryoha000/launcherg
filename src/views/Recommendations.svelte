<script module lang='ts'>
  interface Position {
    scroll: number
    expanded: boolean
  }
  let lastView: { query: string, position: Position } | undefined
</script>

<script lang='ts'>
  import type { RouteResult } from '@mateothegreat/svelte5-router'
  import type { RecommendationReason } from '@/lib/ratings'
  import type { RecommendationMode } from '@/store/recommendations'
  import { goto } from '@mateothegreat/svelte5-router'
  import HomeCover from '@/components/Home/HomeCover.svelte'
  import RatingCard from '@/components/RatingCard.svelte'
  import RecommendationInfo from '@/components/RecommendationInfo.svelte'
  import RecommendationReasons from '@/components/RecommendationReasons.svelte'
  import Button from '@/components/UI/Button.svelte'
  import { ratingProfile } from '@/lib/data/queries/ratings'
  import { groupRecommendations, recommendationCards } from '@/lib/ratings'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { recommendationHref, recommendations } from '@/store/recommendations'
  import { sidebarWorks } from '@/store/sidebarWorks'
  import { buildPath } from '@/store/tabs/schema'

  const modes = [
    ['おすすめ順', 'おすすめ順'],
    ['好きな作品に似ている', '似た作品'],
    ['好みに合うPOV', 'POV'],
    ['好きなシリーズの続き', 'シリーズ'],
    ['ブランド別', 'ブランド'],
    ['シナリオ担当別', '脚本'],
    ['未開拓のブランド', '未開拓'],
    ['積んでいる名作', '名作'],
  ] as const satisfies ReadonlyArray<readonly [RecommendationMode, string]>
  const picks = $derived($recommendations?.picks ?? [])
  const works = $derived(new Map($sidebarWorks.filter(w => w.erogamescapeId && !w.isHidden).map(w => [w.erogamescapeId, w])))
  const { route }: { route: RouteResult } = $props()
  // ルーターはクエリの値を数値等に変換するため、IDや理由名はURLからそのまま読む。
  const query = $derived(route ? window.location.search : '')
  const params = $derived(new URLSearchParams(query))
  const mode = $derived(modes.find(([value]) => value === params.get('mode'))?.[0] ?? 'おすすめ順')
  const key = $derived(params.get('reason') ?? '')
  const groups = $derived(mode === 'おすすめ順' ? [] : groupRecommendations(picks, mode))
  const selected = $derived(groups.find(group => group.reason.key === key) ?? (groups.length === 1 ? groups[0] : undefined))
  const items = $derived(recommendationCards(picks, mode, selected?.reason.key))
  const detailId = $derived(params.get('detail'))
  const detail = $derived(detailId ? picks.find(item => item.work.id === detailId) : undefined)
  let scroller: HTMLDivElement
  let scroll = 0

  // 別タブに移る前のスクロールは、絞り込み時に履歴へ保存した位置より新しい。
  const position = $derived.by((): Position => {
    if (lastView?.query === query)
      return lastView.position
    return window.history.state?.recommendation ?? { scroll: 0, expanded: false }
  })
  let expanded = $derived(position.expanded)
  $effect(() => {
    const activeQuery = query
    scroller.scrollTop = scroll = position.scroll
    return () => {
      lastView = { query: activeQuery, position: { scroll, expanded } }
    }
  })

  function select(next: RecommendationMode, reason = '', detail = '') {
    const href = recommendationHref(next, reason, detail)
    if (href === window.location.pathname + window.location.search)
      return

    const current = { scroll: scroller.scrollTop, expanded }
    lastView = undefined
    window.history.replaceState({ ...window.history.state, recommendation: current }, '')
    const recommendation = detail ? current : { scroll: 0, expanded: false }
    window.history.pushState({ recommendation, fromList: !!detail }, '', href)
  }

  function closeDetail() {
    if (window.history.state?.fromList)
      window.history.back()
    else
      window.history.replaceState(window.history.state, '', recommendationHref(mode, key))
  }

  function showReason(reason: RecommendationReason) {
    select(reason.kind, reason.key)
  }
</script>

<div class='scroller h-full overflow-y-auto text-text-primary' bind:this={scroller} onscroll={() => scroll = scroller.scrollTop}>
  <div class='page mx-auto max-w-6xl'>
    <header class='flex flex-wrap items-center gap-2'>
      <h1 class='flex items-center gap-2 text-xl font-semibold'><span class='i-material-symbols-auto-awesome-rounded h-6 w-6 text-[#81ddbe]'></span>おすすめ</h1>
      {#if $recommendations}
        <span class='text-sm text-text-secondary'>{items.length}本</span>
        <RecommendationInfo threshold={$recommendations.threshold} />
      {/if}
      <Button small appendClass='ml-auto' text='マイベスト' leftIcon='i-material-symbols-trophy-outline-rounded'
              onclick={() => goto(buildPath(ROUTE_REGISTRY.find(r => r.kind === 'my-best')!))} />
    </header>
    {#if !$ratingProfile}
      <p class='empty'>マイベストで批評空間と連携すると、あなたの評価をもとにおすすめが表示されます。</p>
    {:else}
      {#if $ratingProfile.writersIncomplete}
        <p class='mt-4 text-sm text-text-secondary'>シナリオ担当の情報を一部取得できませんでした。マイベストから再同期できます。</p>
      {/if}
      {#if $recommendations?.status === 'loading'}
        <p role='status' class='mt-4 text-sm text-text-secondary'>中央値・シリーズ・POVを取得しています…</p>
      {:else if $recommendations?.status === 'offline'}
        <p role='status' class='mt-4 text-sm text-text-secondary'>公開統計を取得できなかったため、{$recommendations.hasCatalog ? '前回の統計' : 'ブランド・脚本の評価'}で表示しています。</p>
      {/if}
      {#if !picks.length && $recommendations?.status !== 'loading'}
        <p class='empty'>所持作品のうち、未評価・未起動で好みに合うゲームはまだありません。</p>
      {:else}
        <nav aria-label='おすすめの表示方法'>
          {#each modes as [value, label]}
            <button title={value} aria-label={value} aria-pressed={mode === value} onclick={() => select(value)}>{label}</button>
          {/each}
          <select aria-label='おすすめの表示方法' value={mode} onchange={e => select(modes[e.currentTarget.selectedIndex][0])}>
            {#each modes as [value]}
              <option {value}>{value}</option>
            {/each}
          </select>
        </nav>

        {#if groups.length && mode !== '積んでいる名作'}
          <div class='filters'>
            <select aria-label='おすすめ理由で絞り込む' value={selected?.reason.key ?? ''} onchange={e => select(mode, e.currentTarget.value)}>
              {#if groups.length > 1}<option value=''>すべての理由</option>{/if}
              {#each groups as { reason, picks: choices } (reason.key)}
                <option value={reason.key}>{reason.label}（{choices.length}本）</option>
              {/each}
            </select>
            {#if selected?.reason.count}
              <button class='evidence' aria-expanded={expanded} onclick={() => expanded = !expanded}>
                過去の評価 {selected.reason.count}本・平均{selected.reason.average}点
                <span class='i-material-symbols-expand-more-rounded h-4 w-4' class:rotate-180={expanded}></span>
              </button>
            {/if}
          </div>
          {#if selected && expanded}
            <section class='mb-5 rounded-lg bg-[#191e26] p-4'>
              <h2 class='mb-3 text-sm font-medium'>おすすめのもとになった作品</h2>
              <div class='gallery'>
                {#each selected.reason.ratings as rating (rating.id)}
                  <RatingCard {rating} work={works.get(rating.id)} showDate={false} />
                {/each}
              </div>
            </section>
          {/if}
        {/if}

        <div class='gallery'>
          {#each items as { pick, reason } (pick.work.id)}
            <article class='min-w-0'>
              <HomeCover work={pick.work} height={138} caption />
              <button class='reason' aria-haspopup='dialog' aria-label={`${pick.work.title}のおすすめ理由`}
                      title={reason ? `${reason.label} · おすすめの理由を見る` : 'おすすめの理由を見る'} onclick={() => select(mode, key, pick.work.id)}>
                <span class='truncate'>{pick.waiting ? '未プレイの前作あり' : reason?.label ?? 'おすすめの理由'}</span>
                <span class='i-material-symbols-chevron-right-rounded h-4 w-4 shrink-0'></span>
              </button>
            </article>
          {:else}
            {#if $recommendations?.status !== 'loading'}
              <p class='empty col-span-full'>この条件に合うおすすめはありません。</p>
            {/if}
          {/each}
        </div>
      {/if}
    {/if}
  </div>
</div>

{#if detail}
  <RecommendationReasons pick={detail} onselect={showReason} onclose={closeDetail} />
{/if}

<style>
  .scroller { scrollbar-gutter:stable; }
  .page { container-type:inline-size;padding:clamp(16px,3vw,32px); }
  nav { display:flex;gap:clamp(12px,2.5cqw,28px);border-bottom:1px solid #39434e;margin:16px 0 22px; }
  button,select { color:#aebdce;background:transparent;font-size:13px; }
  nav button { padding:9px 0;border-bottom:2px solid transparent; }
  nav button:hover { color:white; }
  nav button[aria-pressed=true] { color:#81ddbe;border-color:currentColor; }
  select { max-width:100%;background:#2c333d;border:1px solid #424c58;border-radius:6px;padding:6px 10px; }
  nav select { display:none; }
  @container (max-width:560px) {
    nav { border:0;margin:14px 0; }
    nav button { display:none; }
    nav select { display:block; }
  }
  .filters { display:flex;flex-wrap:wrap;align-items:center;gap:10px 18px;margin:-4px 0 20px; }
  .filters select { width:330px; }
  .gallery { display:grid;grid-template-columns:repeat(auto-fill,minmax(min(165px,100%),1fr));gap:26px 20px; }
  article { content-visibility:auto;contain-intrinsic-size:auto 188px; }
  .reason,.evidence { display:flex;align-items:center;max-width:100%;gap:3px; }
  .reason { margin-top:3px;font-size:12px;color:#a0afbf; }
  .reason:hover,.evidence:hover { color:#81ddbe; }
  button:focus-visible,select:focus-visible { outline:2px solid #81ddbe;outline-offset:2px; }
  .empty { margin-top:32px;color:#aebdce;font-size:14px; }
</style>
