<script lang='ts'>
  import { route } from '@mateothegreat/svelte5-router'
  import { convertFileSrc } from '@tauri-apps/api/core'
  import { onMount, tick } from 'svelte'
  import PlayRecording from '@/components/PlayRecording.svelte'
  import { usePlayRecords, useRecording } from '@/lib/data/queries/play'
  import { ratingProfile } from '@/lib/data/queries/ratings'
  import { dateKey, duration, interruption, reviewsByDay, sum, summarize } from '@/lib/playHistory'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { historyView as view } from '@/store/playHistory'
  import { sidebarWorks } from '@/store/sidebarWorks'
  import { buildPath } from '@/store/tabs/schema'

  const recording = useRecording()
  const records = usePlayRecords()
  const works = $derived(new Map($sidebarWorks.filter(w => !w.isHidden).map(w => [w.id, w])))
  const work = $derived(works.get($view.workId))
  let today = $state(dateKey(new Date()))
  const reviews = $derived(reviewsByDay($ratingProfile?.ratings ?? [], $sidebarWorks, work))
  const reviewDates = $derived([...reviews.keys()].filter(day => day <= today).sort().reverse())
  const selectedReviews = $derived(reviews.get($view.day) ?? [])
  const rows = $derived(($records.data ?? []).filter(r => works.has(r.workId)))
  const year = $derived(Number($view.month.slice(0, 4)))
  const month = $derived(Number($view.month.slice(5)))
  const prefix = $derived($view.period === '月' ? $view.month : $view.period === '年' ? String(year) : '')
  const stats = $derived(summarize(rows, prefix, work?.id))
  const entries = $derived($view.day ? stats.rows.filter(r => r.day === $view.day).reverse() : stats.rows)
  const calendar = $derived(Array.from({ length: new Date(year, month, 0).getDate() }, (_, i) => dateKey(new Date(year, month - 1, i + 1))))
  const bars = $derived(prefix
    ? Array.from({ length: 12 }, (_, i) => dateKey(new Date(year, i, 1)).slice(0, 7))
    : [...stats.periods.keys()].sort())
  const max = $derived(Math.max(1, ...stats.periods.values()))
  const start = $derived([...stats.days.keys()].sort()[0]?.slice(0, 7))
  const title = $derived(prefix ? `${year}年${prefix.length === 7 ? `${month}月` : ''}` : 'すべての期間')
  const current = $derived(today.slice(0, prefix.length))
  const colors = ['#303944', '#284e47', '#286855', '#238362', '#42ad83']

  let scroller: HTMLDivElement
  let failedCovers = $state<Record<string, boolean>>({})
  onMount(() => {
    scroller.scrollTop = $view.scroll
    const id = setInterval(() => today = dateKey(new Date()), 60000)
    return () => clearInterval(id)
  })

  function select(period: string, value = $view.month) {
    $view.period = period
    $view.month = value > today.slice(0, 7) ? today.slice(0, 7) : value
    $view.day = ''
    $view.expanded = false
  }
  function move(step: number) {
    const offset = $view.period === '月' ? step : step * 12
    select($view.period, dateKey(new Date(year, month - 1 + offset, 1)).slice(0, 7))
  }
  function filter(id: string) {
    $view.workId = id
    scroller.scrollTop = 0
  }

  async function selectDay(day: string) {
    if (day && !day.startsWith($view.month))
      select('月', day.slice(0, 7))
    $view.day = day
    if (reviews.has(day)) {
      await tick()
      scroller?.querySelector('.review')?.scrollIntoView({ block: 'nearest' })
    }
  }
</script>

<div class='history' bind:this={scroller} onscroll={() => $view.scroll = scroller.scrollTop}>
  <div class='content'>
    <header>
      <h1><span class='i-material-symbols-bar-chart-rounded'></span>プレイ記録</h1>
      <nav aria-label='集計期間'>
        {#each ['月', '年', '累計'] as period}
          <button aria-pressed={$view.period === period} onclick={() => select(period)}>{period}</button>
        {/each}
      </nav>
    </header>
    {#if !$recording.data}<div class='mb-5'><PlayRecording /></div>{/if}
    {#if work}
      <div class='filter'>
        <button class='control' onclick={() => filter('')}>全作品へ</button>
        <strong title={work.title}>{work.title}</strong>
        <a use:route href={`${buildPath(ROUTE_REGISTRY.find(r => r.kind === 'works')!, work.id)}?${new URLSearchParams({ gamename: work.title })}`}>作品詳細</a>
      </div>
    {/if}
    {#if $records.isError}
      <p role='alert'>記録を読み込めませんでした。 <button class='control' onclick={() => $records.refetch()}>再試行</button></p>
    {:else if $records.isPending}
      <p>読み込んでいます…</p>
    {:else}
      <div class='date'>
        {#if prefix}
          <button class='control' aria-label='前の{$view.period}' onclick={() => move(-1)}><span class='i-material-symbols-chevron-left-rounded'></span></button>
          <b>{title}</b>
          <button class='control' aria-label='次の{$view.period}' disabled={prefix >= current} onclick={() => move(1)}><span class='i-material-symbols-chevron-right-rounded'></span></button>
          <button class='control' onclick={() => select($view.period, today.slice(0, 7))}>{$view.period === '月' ? '今月' : '今年'}</button>
        {:else}
          <b>{title}</b>
          {#if start}<small>{start.replace('-', '年')}月から記録</small>{/if}
        {/if}
      </div>
      <div class='summary'>
        <div><small>プレイ時間</small><b>{duration(stats.total)}</b></div>
        <div><small>遊んだ日数</small><b>{stats.days.size}<span>日</span></b></div>
        <div>
          <small>{work ? '起動回数' : '遊んだ作品'}</small>
          <b>{#if work && stats.rows.length && stats.rows.every(r => r.legacy)}不明{:else}{work ? stats.launches : stats.ranking.length}<span>{work ? '回' : '本'}</span>{/if}</b>
        </div>
      </div>
      {#if $view.period === '月'}
        <div class='calendar'>
          {#each ['日', '月', '火', '水', '木', '金', '土'] as label}<small>{label}</small>{/each}
          {#each calendar as day, i}
            {@const seconds = stats.days.get(day) ?? 0}
            {@const posts = reviews.get(day)}
            {@const label = `${month}月${i + 1}日 ${duration(seconds)}${posts ? ` 感想${posts.length}件` : ''}`}
            <button class:today={day === today} aria-label={label} title={posts ? [label, ...posts.map(r => `${r.title} · ${r.score}点`)].join('\n') : label} aria-pressed={$view.day === day}
                    disabled={day > today} style:grid-column-start={i ? undefined : new Date(year, month - 1, 1).getDay() + 1}
                    style:background={colors[seconds ? Math.min(4, 1 + Math.floor(seconds / 3600)) : 0]}
                    onclick={() => selectDay($view.day === day ? '' : day)}>
              <span class='day-number'>{i + 1}{#if posts}<span aria-hidden='true' class='review-icon i-material-symbols-chat-bubble-rounded'></span>{/if}</span>
              {#if seconds}<span class='time'>{duration(seconds, true)}</span>{/if}
            </button>
          {/each}
        </div>
        <div class='scale'>
          {#if reviewDates.length}
            <label class='review-dates'>
              <span aria-hidden='true' class='review-icon i-material-symbols-chat-bubble-rounded'></span>
              <select aria-label='感想の投稿日に移動' value={reviews.has($view.day) ? $view.day : ''} onchange={e => selectDay(e.currentTarget.value)}>
                <option value=''>感想の投稿日</option>
                {#each reviewDates as day}
                  {@const posts = reviews.get(day)!}
                  <option value={day}>{day.replaceAll('-', '/')} · {posts[0].title}{posts.length > 1 ? ` ほか${posts.length - 1}件` : ''}</option>
                {/each}
              </select>
            </label>
          {/if}
          0分{#each colors as color}<i style:background={color}></i>{/each}3時間以上
        </div>
      {:else if bars.length}
        <div class='bars'>
          {#each bars as bar}
            {@const seconds = stats.periods.get(bar) ?? 0}
            {@const label = prefix ? `${Number(bar.slice(5))}月` : `${bar}年`}
            <button title={`${label} ${duration(seconds)}`} aria-label={`${label} ${duration(seconds)}`}
                    disabled={bar > today.slice(0, bar.length)} onclick={() => prefix ? select('月', bar) : select('年', `${bar}-01`)}>
              {#if seconds}<span>{duration(seconds, true)}</span>{/if}
              <i style:height={`${Math.max(2, seconds / max * 118)}px`}></i>{label}
            </button>
          {/each}
        </div>
      {/if}

      <section class='breakdown'>
        {#if $view.day}
          <div class='heading'>
            <h2>{month}月{Number($view.day.slice(8))}日 {entries.length ? duration(sum(entries)) : ''}</h2>
            <button class='control' onclick={() => $view.day = ''}>月全体に戻る</button>
          </div>
        {:else}
          <h2>{work ? 'プレイ履歴' : '作品別のプレイ時間'}</h2>
        {/if}
        {#if selectedReviews.length}
          <section class='reviews' aria-label='批評空間の一言感想'>
            {#each selectedReviews as review (review.id)}
              <article class='review'>
                <div><span aria-hidden='true' class='review-icon i-material-symbols-chat-bubble-rounded'></span>一言感想 <b>{review.title}</b><em>{review.score}点</em></div>
                <p>{review.comment}</p>
              </article>
            {/each}
          </section>
        {/if}
        {#if !entries.length && !selectedReviews.length}
          <p class='empty'>{!rows.length && $recording.data ? '次にLaunchergからゲームを起動すると、ここにプレイ時間が残ります。' : prefix || $view.day ? `この${$view.day ? '日' : $view.period}の記録はありません。` : 'まだ記録はありません。'}</p>
        {:else if $view.day || work}
          {#each entries as entry}
            {@const game = works.get(entry.workId)}
            <div class='entry'>
              {#if !$view.day}<span>{entry.day ? entry.day.replaceAll('-', '/') : '日付不明'}</span>{/if}
              <small>{entry.first ? `${entry.first.slice(0, 5)} – ${entry.active ? '計測中' : entry.last?.slice(0, 5)}` : '時刻不明'}</small>
              {#if !work && game}<button onclick={() => filter(entry.workId)}>{game.title}</button>{/if}
              {#if !entry.started && !entry.legacy}<small>前日から継続</small>{/if}
              {#if interruption(entry) >= 60}<small>中断 {duration(interruption(entry))}</small>{/if}
              <b>{duration(entry.seconds)}</b>
            </div>
          {/each}
        {:else}
          {#each stats.ranking.slice(0, $view.expanded ? undefined : 4) as [id, seconds], i}
            {@const game = works.get(id)}
            {#if game}
              <button class='rank' onclick={() => filter(id)}>
                <small>{i + 1}</small>
                {#if game.thumbnail?.path && !failedCovers[game.thumbnail.path]}
                  {@const path = game.thumbnail.path}
                  <img src={convertFileSrc(path)} alt='' onerror={() => failedCovers[path] = true} />
                {:else}
                  <span class='i-material-symbols-sports-esports-outline-rounded'></span>
                {/if}
                <div><strong title={game.title}>{game.title}</strong><i style:width={`${100 * seconds / stats.ranking[0][1]}%`}></i></div>
                <span>{duration(seconds)}</span>
              </button>
            {/if}
          {/each}
          {#if stats.ranking.length > 4}
            <button class='more' onclick={() => $view.expanded = !$view.expanded}>{$view.expanded ? '折りたたむ' : `ほか${stats.ranking.length - 4}本を表示`}</button>
          {/if}
        {/if}
        {#if entries.some(r => r.legacy)}<p class='note'>旧記録は時刻と起動回数が不明です。日付不明の時間は累計にのみ含みます。</p>{/if}
      </section>
    {/if}
  </div>
</div>

<style>
  .history { height:100%; overflow-y:auto; color:#e5ecf5; font-size:14px; font-variant-numeric:tabular-nums; }
  .content { max-width:940px; margin:auto; padding:24px clamp(14px,3vw,34px) 48px; container-type:inline-size; }
  header, h1, nav, .date, .heading, .filter, .entry, .rank, .scale { display:flex;align-items:center;gap:10px; }
  header, .heading { justify-content:space-between;flex-wrap:wrap; }
  header,.filter { margin-bottom:18px; }
  h1 { font-size:20px;font-weight:600; }
  h1 span { color:#81ddbe;width:22px;height:22px; }
  h2 { font-size:15px;font-weight:600; }
  small, .scale,.empty,.note { color:#aebdce;font-size:12px; }
  button { color:inherit;background:transparent;border-radius:6px; }
  button:disabled { opacity:.35;cursor:default; }
  button:enabled:hover { background:#394450; }
  button:focus-visible { outline:2px solid #a1e8cf; }
  nav { background:#191e26;border-radius:8px;padding:3px;gap:2px; }
  nav button { padding:5px 16px;color:#b7c5d5;font-size:13px; }
  nav button[aria-pressed=true] { background:#424d59;color:white; }
  .control { display:grid;place-items:center;flex:none;border:1px solid #424c58;background:#2c333d;font-size:12px;padding:4px 9px;height:29px; }
  .control:has(span) { width:29px;padding:0; }
  .control span { width:18px;height:18px; }
  .date b { min-width:96px;text-align:center;font-size:16px; }
  .filter a, .more { color:#81ddbe;flex:none;margin-left:auto; }
  .summary { display:grid;grid-template-columns:1.4fr 1fr 1fr;margin:18px 0; }
  .summary div+div { border-left:1px solid #424c58;padding-left:5cqw; }
  .summary b { display:block;font-size:clamp(17px,4cqw,27px);font-weight:600; }
  .summary div:first-child b { color:#81ddbe; }
  .summary span { font-size:14px;margin-left:5px;font-weight:400; }
  .calendar { display:grid;grid-template-columns:repeat(7,minmax(0,1fr));gap:5px; }
  .calendar small { text-align:center; }
  .calendar button { display:flex;align-items:center;justify-content:space-between;padding:0 9px;font-size:13px;height:clamp(34px,5.3cqw,46px); }
  .calendar button:hover:enabled { filter:brightness(1.22); }
  .calendar .time { font-size:12px;font-weight:600; }
  .day-number, .review-dates, .review div { display:flex;align-items:center;gap:5px; }
  .review-icon { color:#ffda91;width:14px;height:14px;flex:none; }
  .day-number .review-icon { filter:drop-shadow(0 1px 1px #10203080); }
  .review-dates { margin-right:auto;min-width:0;max-width:45%;font-size:12px; }
  .review-dates select { background:#222830;color:#ffda91;min-width:0;text-overflow:ellipsis;cursor:pointer;padding:3px 0; }
  .reviews { margin-top:12px;display:grid;gap:8px; }
  .review { padding:12px 14px;border-radius:8px;background:#2b323d;overflow-wrap:anywhere;scroll-margin-bottom:16px; }
  .review div { color:#ffda91;font-size:12px;flex-wrap:wrap; }
  .review b { color:#e5ecf5;font-size:14px;font-weight:500;margin-inline:4px; }
  .review em { margin-left:auto;font-size:14px;font-weight:600;font-style:normal; }
  .review p { margin-top:6px;white-space:pre-wrap;line-height:1.7; }
  .calendar .today { box-shadow:inset 0 0 0 1px #80ddbe; }
  .calendar [aria-pressed=true] { outline:2px solid white; }
  .scale { justify-content:flex-end;gap:4px;margin-top:9px;font-size:11px; }
  i { display:block;background:#69cfac;border-radius:3px; }
  .scale i { height:11px;width:14px; }
  .bars { display:flex;gap:3px;flex-wrap:wrap; }
  .bars button { flex:1; display:flex;align-items:center;justify-content:flex-end;flex-direction:column;font-size:12px;height:175px;min-width:7%;gap:5px; }
  .bars i { width:65%;max-width:56px; }
  .bars span { font-size:11px;color:#aebdce; }
  .breakdown { border-top:1px solid #424c58;margin-top:18px;padding-top:16px; }
  .rank { width:100%;padding:7px;text-align:left;gap:14px; }
  .rank div { flex:1;min-width:0; }
  .rank i { height:4px;margin-top:6px; }
  strong, .entry button { display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;font-weight:500; }
  .rank img,.rank span:first-of-type:not(:last-child) { object-fit:contain;width:35px;height:40px;color:#94abbf; }
  .rank span:last-child { min-width:90px;text-align:right; }
  .entry { padding:13px 0;flex-wrap:wrap;border-bottom:1px solid #353f4b; }
  .entry button { max-width:50%; }
  .entry b { margin-left:auto;font-weight:500; }
  .empty,.more { display:block;text-align:center;margin:16px auto;padding:12px; }
  .note { margin-top:16px; }
  h2 + .rank { margin-top:6px; }
  @container (max-width:680px) {
    .calendar button { padding:0 5px; }
    .day-number { gap:2px; }
  }
  @container (max-width:575px) {
    .calendar button { justify-content:center;padding:0; }
    .calendar .time,.bars span { display:none; }
    .day-number .review-icon { width:11px;height:11px; }
    .scale { flex-wrap:wrap; }
    .summary div+div { padding-left:3cqw; }
    .rank { gap:7px;padding-inline:0; }
    .rank span:last-child { min-width:70px; }
    .bars button { font-size:11px; }
  }
</style>
