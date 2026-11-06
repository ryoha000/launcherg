<script lang='ts'>
  import type { ScanProgressState } from '@/components/Sidebar/useImportProgress.svelte'
  import ElapsedTimeLabel from '@/components/Sidebar/ElapsedTimeLabel.svelte'
  import ScanTaskItem from '@/components/Sidebar/ScanTaskItem.svelte'
  import ModalBase from '@/components/UI/ModalBase.svelte'
  import ScanReviewList from './ScanReviewList.svelte'

  interface Props {
    isOpen: boolean
    progress: ScanProgressState
    panelClass?: string
    onclose?: () => void
  }

  const {
    isOpen,
    progress,
    panelClass = 'max-w-120',
    onclose,
  }: Props = $props()

  const formatNumber = (value: number) => new Intl.NumberFormat('ja-JP').format(value)

  const exploreDescription = $derived.by(() => {
    if (progress.explore.status === 'idle') {
      return '開始を待っています'
    }
    if (progress.explore.status === 'done') {
      return `${formatNumber(progress.explore.discoveredCandidates)}件のファイルが見つかりました`
    }
    return `${formatNumber(progress.explore.discoveredCandidates)}件のファイルを発見 / 検索中：${progress.explore.currentPath ?? '-'}`
  })

  const judgeDescription = $derived.by(() => {
    const judged = formatNumber(progress.judge.judgedCount)
    const recognized = formatNumber(progress.judge.recognizedCount)
    if (progress.judge.totalCandidates !== null) {
      return `${judged} / ${formatNumber(progress.judge.totalCandidates)}件を確認 / ${recognized}件のゲームを特定`
    }
    return `${judged}件を確認 / ${recognized}件のゲームを特定`
  })

  const imageDescription = $derived.by(() => {
    if (progress.images.status === 'idle') {
      return '開始を待っています'
    }
    if (progress.images.status === 'done') {
      return `${formatNumber(progress.images.processedCount)}件の処理が完了しました`
    }
    if (progress.images.totalCount !== null) {
      return `${formatNumber(progress.images.processedCount)} / ${formatNumber(progress.images.totalCount)}件の処理が完了`
    }
    return `${formatNumber(progress.images.processedCount)}件の処理が完了`
  })
</script>

<ModalBase {isOpen} panelClass={panelClass} {onclose}>
  <div class='w-full p-5 space-y-4'>
    <div class='space-y-3'>
      <ScanTaskItem
        status={progress.explore.status}
        title='フォルダ内のファイルを探す'
        description={exploreDescription}
      />
      <ScanTaskItem
        status={progress.judge.status}
        title='ゲーム名を確認する'
        description={judgeDescription}
      />
      <ScanTaskItem
        status={progress.images.status}
        title='ゲームの画像を取得する'
        description={imageDescription}
      />
    </div>
    <ElapsedTimeLabel value={progress.elapsedSeconds} />
    <ScanReviewList reviews={progress.reviews} onopen={onclose} />
  </div>
</ModalBase>
