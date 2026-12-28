<script lang='ts'>
  import type { SidebarWorkItem } from '@/store/sidebarWorks'
  import { route } from '@mateothegreat/svelte5-router'
  import { convertFileSrc } from '@tauri-apps/api/core'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { buildPath } from '@/store/tabs/schema'

  const { work, played, height, caption = false }: { work: SidebarWorkItem, played?: boolean, height: number, caption?: boolean } = $props()
  const href = $derived(`${buildPath(ROUTE_REGISTRY.find(r => r.kind === 'works')!, work.id)}?${new URLSearchParams({ gamename: work.title })}`)
  const title = $derived(played == null ? work.title : `${work.title}\n${played ? '最終起動' : '登録日時'} ${played ? work.lastPlayAt : work.registeredAt}`)
  let failedPath = $state('')
  let failedIcon = $state('')
</script>

<a
  use:route {href} {title} aria-label={work.title}
  class='block w-full overflow-hidden rounded transition focus-visible:ring-2 hover:brightness-115'
>
  <div class:framed={caption} style:height='{height}px'>
    {#if work.thumbnail?.path && failedPath !== work.thumbnail.path}
      <img class='h-full w-full object-contain' loading='lazy' decoding='async' src={convertFileSrc(work.thumbnail.path)} alt="" onerror={() => failedPath = work.thumbnail?.path ?? ''} />
    {:else}
      <div class='h-full flex flex-col items-center justify-center gap-1 border border-border-primary rounded bg-bg-secondary px-2 text-(center body2 text-primary) font-medium'>
        {#if work.icon?.path && failedIcon !== work.icon.path && height >= 84}
          <img class='h-8 w-8 object-contain' src={convertFileSrc(work.icon.path)} alt="" onerror={() => failedIcon = work.icon?.path ?? ''} />
        {/if}
        {#if !caption}
          <span class='line-clamp-2 break-all'>{work.title}</span>
        {:else if !work.icon?.path || failedIcon === work.icon.path}
          <span class='i-material-symbols-videogame-asset-outline-rounded h-9 w-9 text-text-secondary'></span>
        {/if}
      </div>
    {/if}
  </div>
  {#if caption}
    <span class='mt-2 block truncate text-sm text-[#e0e6ee] font-medium'>{work.title}</span>
  {/if}
</a>

<style>
  .framed { background:#191e26;border-radius:7px;overflow:hidden; }
</style>
