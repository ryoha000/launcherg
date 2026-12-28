<script module lang='ts'>
  import type { RatingOrder } from '@/lib/ratings'

  let lastView: { username?: string, order: RatingOrder, year: string, scroll: number } | undefined
</script>

<script lang='ts'>
  import { goto } from '@mateothegreat/svelte5-router'
  import { onMount } from 'svelte'
  import RatingCard from '@/components/RatingCard.svelte'
  import RatingSettings from '@/components/RatingSettings.svelte'
  import Button from '@/components/UI/Button.svelte'
  import { ratingError, ratingProfile, syncingRatings, syncRatings } from '@/lib/data/queries/ratings'
  import { groupRatings, ratingOrders, visibleRatings } from '@/lib/ratings'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { recommendationHref } from '@/store/recommendations'
  import { sidebarWorks } from '@/store/sidebarWorks'
  import { buildPath } from '@/store/tabs/schema'

  let scroller: HTMLDivElement
  let scroll = 0
  let year = $state('')
  let order = $state<RatingOrder>('点数順')
  onMount(() => {
    if (lastView && lastView.username === $ratingProfile?.username) {
      year = lastView.year
      order = lastView.order
      const top = lastView.scroll
      requestAnimationFrame(() => {
        if (scroller)
          scroller.scrollTop = top
      })
    }
    return () => {
      lastView = { username: $ratingProfile?.username, year, order, scroll }
    }
  })
  const works = $derived(new Map($sidebarWorks.filter(w => w.erogamescapeId && !w.isHidden).map(w => [w.erogamescapeId, w])))
  const all = $derived(visibleRatings($ratingProfile?.ratings ?? [], $sidebarWorks))
  const years = $derived([...new Set(all.map(r => r.date.slice(0, 4)).filter(Boolean))].sort().reverse())
  const selected = $derived(year ? all.filter(r => r.date.startsWith(year)) : all)
  const groups = $derived(groupRatings(selected, order))
  const average = $derived(selected.length ? (selected.reduce((sum, r) => sum + r.score, 0) / selected.length).toFixed(1) : '—')
  $effect(() => {
    if (!years.includes(year))
      year = ''
  })
</script>

<div bind:this={scroller} onscroll={() => scroll = scroller.scrollTop} class='h-full overflow-y-auto text-text-primary'>
  <div class='mx-auto max-w-6xl p-8'>
    <header class='flex flex-wrap items-center gap-3'>
      <h1 class='mr-auto flex items-center gap-2 text-xl font-semibold'><span class='i-material-symbols-trophy-outline-rounded h-6 w-6 text-[#81ddbe]'></span>マイベスト</h1>
      {#if $ratingProfile}
        <Button small text='おすすめ' leftIcon='i-material-symbols-auto-awesome-rounded' onclick={() => goto(recommendationHref())} />
        <button class='user truncate' title='連携設定を開く' onclick={() => goto(buildPath(ROUTE_REGISTRY.find(r => r.kind === 'settings')!))}>{$ratingProfile.username}</button>
        <Button small text={$syncingRatings ? '同期中…' : '同期'} leftIcon='i-material-symbols-sync-rounded' disabled={$syncingRatings} onclick={() => $ratingProfile && syncRatings($ratingProfile.username)} />
      {/if}
    </header>
    {#if !$ratingProfile}
      <div class='mx-auto mt-12 max-w-lg border border-border-primary rounded-xl bg-bg-secondary p-6'>
        <p class='mb-4 text-lg font-semibold'>お気に入りの作品を点数順に振り返る</p>
        <RatingSettings />
      </div>
    {:else}
      {#if $ratingError}<p role='alert' class='mt-4 text-sm text-accent-error'>{$ratingError} 前回のデータを表示しています。</p>{/if}
      <div class='summary'>
        <div>評価した作品<b>{selected.length}<small>本</small></b></div>
        <div>平均点<b>{average}<small>点</small></b></div>
        <div>90点以上<b>{selected.filter(r => r.score >= 90).length}<small>本</small></b></div>
      </div>
      <div class='flex flex-wrap items-center justify-between gap-3'>
        <nav aria-label='並び替え'>
          {#each ratingOrders as label}
            <button aria-pressed={order === label} onclick={() => order = label}>{label}</button>
          {/each}
        </nav>
        <select aria-label='登録年' bind:value={year}>
          <option value=''>全期間</option>
          {#each years as y}<option value={y}>{y}年</option>{/each}
        </select>
      </div>
      {#if order === '登録日順' || order === '年別'}
        <p class='mt-3 text-xs text-text-secondary'>一言感想の登録日を優先し、未登録の場合はプレイ登録日かデータ登録日を使います。</p>
      {/if}
      {#each groups as [label, ratings] (label)}
        <section>
          <h2>{label}<span>{ratings.length}本</span></h2>
          <div class='covers'>
            {#each ratings as rating (rating.id)}
              <RatingCard {rating} work={works.get(rating.id)} showDate={order === '登録日順'} />
            {/each}
          </div>
        </section>
      {:else}
        <p class='mt-8 text-sm text-text-secondary'>表示できる評価がありません。</p>
      {/each}
    {/if}
  </div>
</div>

<style>
  .user { max-width:45%;font-size:13px;color:#aebdce;background:transparent; }
  .user:hover { text-decoration:underline; }
  .summary { display:grid;grid-template-columns:repeat(3,1fr);margin:25px 0;color:#aebdce;font-size:12px; }
  .summary div+div { border-left:1px solid #424c58;padding-left:12%; }
  b { display:block;font-size:24px;color:#f2f6fa;font-weight:600; }
  .summary div:first-child b { color:#81ddbe; }
  small { font-size:13px;margin-left:5px;font-weight:400; }
  nav { display:flex;flex-wrap:wrap;background:#191e26;border-radius:8px;padding:3px;gap:2px; }
  nav button,select { padding:5px 12px;color:#b7c5d5;font-size:13px;border-radius:6px;background:transparent; }
  nav button:hover { background:#333e49; }
  nav button[aria-pressed=true] { background:#424d59;color:white; }
  select { background:#2c333d;border:1px solid #424c58; }
  h2 { display:flex;gap:10px;align-items:center;margin:25px 0 12px;font-size:16px;font-weight:600; }
  h2 span { font-weight:400;font-size:12px;color:#aebdce; }
  h2::after { content:'';height:1px;background:#39434e;flex:1; }
  .covers { display:grid;grid-template-columns:repeat(auto-fill,minmax(min(145px,100%),1fr));gap:18px 14px; }
</style>
