<script lang='ts'>
  import type { SidebarWorkItem } from '@/store/sidebarWorks'
  import { route } from '@mateothegreat/svelte5-router'
  import { convertFileSrc } from '@tauri-apps/api/core'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { buildPath } from '@/store/tabs/schema'

  const { work, played, height }: { work: SidebarWorkItem, played: boolean, height: number } = $props()
  const href = $derived(`${buildPath(ROUTE_REGISTRY.find(r => r.kind === 'works')!, work.id)}?${new URLSearchParams({ gamename: work.title })}`)
  const title = $derived(`${work.title}\n${played ? '最終起動' : '登録日時'} ${played ? work.lastPlayAt : work.registeredAt}`)
  let failedPath = $state('')
  let failedIcon = $state('')
</script>

<a
  use:route {href} {title} aria-label={work.title} style:height='{height}px'
  class='block w-full overflow-hidden rounded transition focus-visible:ring-2 hover:brightness-115'
>
  {#if work.thumbnail?.path && failedPath !== work.thumbnail.path}
    <img class='h-full w-full object-contain' decoding='async' src={convertFileSrc(work.thumbnail.path)} alt="" onerror={() => failedPath = work.thumbnail?.path ?? ''} />
  {:else}
    <div class='h-full flex flex-col items-center justify-center gap-1 border border-border-primary rounded bg-bg-secondary px-2 text-(center body2 text-primary) font-medium'>
      {#if work.icon?.path && failedIcon !== work.icon.path && height >= 84}
        <img class='h-8 w-8 object-contain' src={convertFileSrc(work.icon.path)} alt="" onerror={() => failedIcon = work.icon?.path ?? ''} />
      {/if}
      <span class='line-clamp-2 break-all'>{work.title}</span>
    </div>
  {/if}
</a>
