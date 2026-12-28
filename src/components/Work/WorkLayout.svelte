<script lang='ts'>
  import type { WorkDetailsVm } from '@/lib/command'
  import type { Work } from '@/lib/types'
  import { convertFileSrc } from '@tauri-apps/api/core'
  import Detail from '@/components/Work/Detail.svelte'
  import WorkImage from '@/components/Work/WorkImage.svelte'
  import WorkMain from '@/components/Work/WorkMain.svelte'

  interface Props {
    workDetail: WorkDetailsVm
    workInformation: Work | undefined
    originalPath?: string | null
    autoPlay?: boolean
  }

  const { workDetail, workInformation, originalPath, autoPlay = false }: Props = $props()

  const sources = $derived([
    originalPath && convertFileSrc(originalPath),
    originalPath !== undefined && workInformation?.imgUrl,
    workDetail.thumbnail?.path && convertFileSrc(workDetail.thumbnail.path),
  ].filter((src): src is string => !!src))

  // 元画像の取得を待たず、サムネイルと共通の縦横比で初回からレイアウトを決める。
  const aspectRatio = $derived.by(() => {
    const { width = 0, height = 0 } = workDetail.thumbnail ?? {}
    return width > 0 && height > 0 ? width / height : undefined
  })
  const isLandscape = $derived((aspectRatio ?? 1) > 1)
</script>

<div class={['min-h-0 w-full px-[min(6%,2rem)] py-8 space-y-8', isLandscape ? 'max-w-192' : 'max-w-256']}>
  <div class={['w-full', isLandscape ? 'space-y-8' : 'grid grid-cols-[repeat(auto-fill,_minmax(min(320px,100%),_1fr))] gap-8']}>
    <WorkImage name={workDetail.title} {sources} {aspectRatio} />
    <WorkMain {workDetail} {workInformation} {autoPlay} />
  </div>
  {#if workInformation}
    <Detail work={workInformation} />
  {/if}
</div>
