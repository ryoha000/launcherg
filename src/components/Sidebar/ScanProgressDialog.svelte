<script lang='ts'>
  import type { ScanProgressState } from '@/components/Sidebar/useImportProgress.svelte'
  import ElapsedTimeLabel from '@/components/Sidebar/ElapsedTimeLabel.svelte'
  import ScanTaskItem from '@/components/Sidebar/ScanTaskItem.svelte'
  import ModalBase from '@/components/UI/ModalBase.svelte'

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

  const formatNumber = new Intl.NumberFormat('ja-JP').format

  const exploreDescription = $derived.by(() => {
    if (progress.explore.status === 'idle') {
      return '開始を待っています'
    }
    if (progress.explore.status === 'done') {
      return `${formatNumber(progress.explore.discoveredCandidates)}件のファイルが見つかりました`
    }
    const { visitedFolders, discoveredCandidates, currentPath } = progress.explore
    if (!visitedFolders && !currentPath)
      return 'フォルダを検索しています'
    return `${formatNumber(visitedFolders)}フォルダを検索 / ${formatNumber(discoveredCandidates)}件を発見 / ${currentPath ?? ''}`
  })

  const judgeDescription = $derived.by(() => {
    const judged = formatNumber(progress.judge.judgedCount)
    const recognized = formatNumber(progress.judge.recognizedCount)
    if (progress.judge.totalCandidates !== null) {
      return `${judged} / ${formatNumber(progress.judge.totalCandidates)}件を確認 / ${recognized}件のゲームを特定`
    }
    return `${judged}件を確認 / ${recognized}件のゲームを特定`
  })

  const registrationDescription = $derived.by(() => {
    const { status, saving, processed, total } = progress.registration
    switch (status) {
      case 'idle':
        return '開始を待っています'
      case 'running':
        if (saving)
          return total ? `${formatNumber(total)}件のゲームを登録しています` : '検索結果を保存しています'
        return total
          ? `登録済みのパスを ${formatNumber(processed)} / ${formatNumber(total)}件確認`
          : '登録済みのゲームを確認しています'
      case 'done':
        return processed ? `${formatNumber(processed)}件のゲームを新しく追加しました` : '新しく追加されたゲームはありません'
      default: {
        const _exhaustive: never = status
        return _exhaustive
      }
    }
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
    return progress.images.processedCount
      ? `${formatNumber(progress.images.processedCount)}件の処理が完了`
      : '画像の取得を準備しています'
  })
</script>

<ModalBase {isOpen} panelClass={panelClass} {onclose}>
  <div class='w-full p-5 text-text-primary space-y-4'>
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
        status={progress.registration.status}
        title='重複を確認してゲームを登録する'
        description={registrationDescription}
      />
      <ScanTaskItem
        status={progress.images.status}
        title='ゲームの画像を取得する'
        description={imageDescription}
      />
    </div>
    <ElapsedTimeLabel value={progress.elapsedSeconds} />
  </div>
</ModalBase>
