<script lang='ts'>
  import { convertFileSrc } from '@tauri-apps/api/core'
  import dlsiteIconUrl from '@/assets/dlsite.ico'
  import dmmIconUrl from '@/assets/dmm.ico'
  import egsIconUrl from '@/assets/erogamescape.ico'
  import APopover from '@/components/UI/APopover.svelte'
  import Button from '@/components/UI/Button.svelte'
  import { visibleRows } from '@/components/UI/virtualRows'
  import LinkServiceFilter from '@/components/WorkList/LinkServiceFilter.svelte'
  import { sidebarWorks } from '@/store/sidebarWorks'

  const rowHeight = 56
  let scrollTop = $state(0)
  let viewport = $state(0)

  // ストア別三段階フィルタ（any / linked / unlinked）
  type FilterMode = 'any' | 'linked' | 'unlinked'
  type StoreFilter = { dmm: FilterMode, dlsite: FilterMode, egs: FilterMode }
  let storeFilter: StoreFilter = $state({ dmm: 'any', dlsite: 'any', egs: 'any' })
  const modeLabel = (m: FilterMode) => (m === 'linked' ? 'あり' : m === 'unlinked' ? 'なし' : '全て')
  const storeFilterLabel = $derived.by(() => {
    const allAny = storeFilter.dmm === 'any' && storeFilter.dlsite === 'any' && storeFilter.egs === 'any'
    if (allAny)
      return 'すべて表示'
    const parts: string[] = []
    if (storeFilter.dmm !== 'any')
      parts.push(`DMM:${modeLabel(storeFilter.dmm)}`)
    if (storeFilter.dlsite !== 'any')
      parts.push(`DLsite:${modeLabel(storeFilter.dlsite)}`)
    if (storeFilter.egs !== 'any')
      parts.push(`批評空間:${modeLabel(storeFilter.egs)}`)
    return parts.length > 0 ? parts.join(', ') : 'すべて表示'
  })
  let keyword = $state('')

  const counts = $derived.by(() => {
    let dmm = 0
    let dlsite = 0
    for (const item of $sidebarWorks) {
      if (item.dmm)
        dmm++
      if (item.dlsite)
        dlsite++
    }
    return { dmm, dlsite }
  })

  const filteredItems = $derived.by(() => {
    const q = keyword.trim().toLowerCase()
    if (!q && storeFilter.dmm === 'any' && storeFilter.dlsite === 'any' && storeFilter.egs === 'any')
      return $sidebarWorks
    return $sidebarWorks.filter((w) => {
      const matchDmm = storeFilter.dmm === 'any' || (storeFilter.dmm === 'linked' ? !!w.dmm : !w.dmm)
      const matchDl = storeFilter.dlsite === 'any' || (storeFilter.dlsite === 'linked' ? !!w.dlsite : !w.dlsite)
      const matchEgs = storeFilter.egs === 'any' || (storeFilter.egs === 'linked' ? !!w.erogamescapeId : !w.erogamescapeId)
      if (!(matchDmm && matchDl && matchEgs))
        return false
      if (!q)
        return true
      const inTitle = w.title.toLowerCase().includes(q)
      return inTitle
    })
  })

  const range = $derived(visibleRows(filteredItems.length, rowHeight, scrollTop, viewport))
  const visible = $derived(filteredItems.slice(range.start, range.end))
</script>

<div class='grid grid-(rows-[auto_auto_auto_minmax(0,1fr)]) h-full w-full p-4'>
  <div class='mb-2 text-(h3 text-primary)'>ダウンロード購入作品の管理</div>
  <div class='mb-3 text-(sm text-secondary) -mt-1'>
    取り込み内容を随時見直し、不要な項目を適切に整理できます。<br />
    連携状況を確認しながら、作品一覧を整理できます。
  </div>
  <div class='mb-1 flex items-center gap-3'>
    <APopover>
      {#snippet button()}
        <Button
          text={storeFilterLabel}
          rightIcon='i-material-symbols-arrow-drop-down-rounded'
        />
      {/snippet}
      {#snippet children()}
        <div class='min-w-56 p-2'>
          <LinkServiceFilter bind:filter={storeFilter} />
        </div>
      {/snippet}
    </APopover>
    <input
      class='ml-2 max-w-xs w-full border border-(border-primary) rounded bg-(bg-primary) p-2 text-(text-primary)'
      placeholder='タイトル検索'
      bind:value={keyword}
    />
    <div class='ml-auto text-(sm text-secondary)'>
      全 {$sidebarWorks.length} 件
      <span class='ml-3'>DMM {counts.dmm} 件</span>
      <span class='ml-2'>DLsite {counts.dlsite} 件</span>
    </div>
  </div>
  <div class='overflow-hidden border-(1px border-primary solid) rounded'>
    <div
      class='h-full overflow-auto'
      bind:clientHeight={viewport}
      onscroll={event => scrollTop = Math.floor(event.currentTarget.scrollTop / rowHeight) * rowHeight}
    >
      <table aria-rowcount={filteredItems.length + 1} class='w-full border-separate border-spacing-0 table-fixed whitespace-nowrap text-(left text-primary)'>
        <thead class='sticky top-0 z-20 bg-bg-primary'>
          <tr>
            <th class='w-24 border-(b border-primary) px-2 py-2'>連携</th>
            <th class='w-18 border-(b border-primary) px-2 py-2'></th>
            <th class='w-36 border-(b border-primary) px-2 py-2'>タイトル</th>
          </tr>
        </thead>
        <tbody>
          {#if range.start}
            <tr aria-hidden='true'><td colspan='3' style:height={`${range.start * rowHeight}px`}></td></tr>
          {/if}
          {#each visible as item, index (item.id)}
            <tr aria-rowindex={range.start + index + 2} style:height={`${rowHeight}px`} class='border-(b border-primary solid)'>
              <td class='px-2 py-1'>
                <div class='flex items-center gap-2'>
                  <div class='h-5 w-5'>
                    {#if item.dmm}
                      <img src={dmmIconUrl} alt='DMM' class='h-5 w-5 object-contain' />
                    {/if}
                  </div>
                  <div class='h-5 w-5'>
                    {#if item.dlsite}
                      <img src={dlsiteIconUrl} alt='DLsite' class='h-5 w-5 object-contain' />
                    {/if}
                  </div>
                  <div class='h-5 w-5'>
                    {#if item.erogamescapeId}
                      <img src={egsIconUrl} alt='EGS' class='h-5 w-5 object-contain' />
                    {/if}
                  </div>
                </div>
              </td>
              <td class='px-2 py-1'>
                {#if item.thumbnail}
                  <div class='h-12 w-20 overflow-hidden rounded bg-bg-secondary'>
                    <img src={convertFileSrc(item.thumbnail.path)} alt='thumbnail' class='h-full w-full object-cover' />
                  </div>
                {:else}
                  <div class='h-full w-full'>
                    <div class='h-full w-full'></div>
                  </div>
                {/if}
              </td>
              <td class='w-36 overflow-hidden text-ellipsis whitespace-nowrap px-2 py-1'>{item.title}</td>
            </tr>
          {/each}
          {#if range.end < filteredItems.length}
            <tr aria-hidden='true'><td colspan='3' style:height={`${(filteredItems.length - range.end) * rowHeight}px`}></td></tr>
          {/if}
        </tbody>
      </table>
    </div>
  </div>
</div>
