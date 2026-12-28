<script lang='ts'>
  import type { SidebarWorkItem } from '@/store/sidebarWorks'
  import { convertFileSrc } from '@tauri-apps/api/core'
  import { onTabLinkClick } from '@/router/navigation'

  interface Props {
    work: SidebarWorkItem
    height: number
  }

  const { work, height }: Props = $props()

  const iconSrc = $derived(work.icon?.path ? convertFileSrc(work.icon.path) : '')
  let failed = $state(false)
  $effect(() => {
    if (iconSrc)
      failed = false
  })
</script>

<div
  style:height={`${height}px`}
  class='flex items-center overflow-hidden rounded py-1 pl-2 transition-all hover:bg-bg-secondary'
>
  <a
    href={`/works/${work.id}?gamename=${work.title}`}
    class='h-12 w-full flex flex-(1) items-center gap-2 pr-2'
    onclick={onTabLinkClick}
  >
    {#if iconSrc && !failed}<img
      alt='{work.title}_icon'
      src={iconSrc}
      class='h-10 w-10 rounded'
      loading='lazy'
      onerror={() => failed = true}
    />{:else}<div class='h-10 w-10 flex shrink-0 items-center justify-center rounded bg-bg-secondary text-text-tertiary'><div class='i-material-symbols-sports-esports-outline-rounded h-6 w-6'></div></div>{/if}
    <div class='max-h-full text-(body text-primary) font-bold'>
      {#if work.isHidden}<span class='i-material-symbols-visibility-off-outline-rounded mr-1 inline-block h-4 w-4 align-middle' title='非表示'></span>{/if}
      {#if work.myScore != null}<span class='mr-1 text-xs text-[#81ddbe]'>{work.myScore}点</span>{/if}
      {work.title}
    </div>
  </a>
</div>
