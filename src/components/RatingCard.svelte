<script lang='ts'>
  import type { Rating } from '@/lib/ratings'
  import type { SidebarWorkItem } from '@/store/sidebarWorks'
  import { goto } from '@mateothegreat/svelte5-router'
  import { convertFileSrc } from '@tauri-apps/api/core'
  import { open } from '@tauri-apps/plugin-shell'
  import { fetchCatalogCover } from '@/lib/data/queries/ratings'
  import { EROGAMESCAPE_BASE_URL } from '@/lib/erogamescape'
  import { difference } from '@/lib/ratings'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { buildPath } from '@/store/tabs/schema'

  const { rating, work, showDate }: { rating: Rating, work?: SidebarWorkItem, showDate: boolean } = $props()
  const diff = $derived(difference(rating))
  const local = $derived(work?.thumbnail?.path)
  let remote = $state('')
  let failed = $state('')
  let visible = $state(false)
  const src = $derived(local && local !== failed ? convertFileSrc(local) : remote)

  function observe(node: HTMLElement) {
    const observer = new IntersectionObserver(([entry]) => {
      if (entry.isIntersecting) {
        visible = true
        observer.disconnect()
      }
    }, { rootMargin: '240px' })
    observer.observe(node)
    return { destroy: () => observer.disconnect() }
  }

  $effect(() => {
    if (visible && (!local || failed === local))
      void fetchCatalogCover(rating.id).then(url => remote = url).catch(() => {})
  })

  function visit() {
    if (work) {
      const path = buildPath(ROUTE_REGISTRY.find(r => r.kind === 'works')!, work.id)
      void goto(`${path}?${new URLSearchParams({ gamename: work.title })}`)
    }
    else {
      void open(`${EROGAMESCAPE_BASE_URL}/game.php?game=${rating.id}`)
    }
  }
</script>

<button use:observe onclick={visit} title={`${rating.title}\n${rating.brand} ${rating.date}\n${rating.comment}`.trim()} class='min-w-0 self-start text-left'>
  <span class='cover'>
    {#if src}
      <img src={src} alt='' loading='lazy' referrerpolicy='no-referrer' onerror={() => {
        if (local && failed !== local)
          failed = local
        else
          remote = ''
      }} />
    {:else}
      <span class='line-clamp-3 px-2 text-center text-sm'>{rating.title}</span>
    {/if}
    <b>{rating.score}<small>点</small></b>
  </span>
  <span class='mt-2 block truncate text-sm font-medium'>
    {#if !work}<i class='i-material-symbols-open-in-new-rounded mr-1 inline-block h-3 w-3' aria-label='批評空間で開く'></i>{/if}{rating.title}
  </span>
  <span class='block truncate text-xs text-[#aebdce]'>
    {#if showDate}
      {rating.date || '日付不明'}
    {:else if diff !== null}
      中央値 {rating.median} <span class:positive={diff > 0}>{diff > 0 ? '+' : ''}{diff}</span>
    {:else}
      中央値なし
    {/if}
  </span>
</button>

<style>
  button { color:inherit;background:transparent;border-radius:6px; }
  .cover { position:relative;display:grid;place-items:center;aspect-ratio: 1.18;overflow:hidden;background:#242b35;border-radius:6px;border:1px solid #39434e; }
  button:hover .cover,button:focus-visible .cover { border-color:#81ddbe; }
  img { position:absolute;width:100%;height:100%;object-fit:contain; }
  b { position:absolute;bottom:5px;left:5px;padding:1px 7px;background:#131c24ed;border-radius:5px;font-size:16px;color:#fff; }
  small { font-size:10px;margin-left:2px; }
  .positive { color:#81ddbe; }
</style>
