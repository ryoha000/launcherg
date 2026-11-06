export interface ScanReview {
  key: string
  title: string
  reason: string
  launches: string[]
  catalogs: string[]
  workId?: string
  registered?: boolean
}

const storageKey = 'launcherg.scanReviews.v1'

export function readScanReviews(): ScanReview[] {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(storageKey) ?? '[]')
    if (!Array.isArray(value))
      return []
    return value.filter((item): item is ScanReview =>
      typeof item?.key === 'string' && typeof item?.title === 'string'
      && typeof item?.reason === 'string'
      && Array.isArray(item?.launches) && item.launches.every((s: unknown) => typeof s === 'string')
      && Array.isArray(item?.catalogs) && item.catalogs.every((s: unknown) => typeof s === 'string'),
    )
  }
  catch { return [] }
}

export function saveScanReviews(reviews: ScanReview[]): void {
  try {
    localStorage.setItem(storageKey, JSON.stringify(reviews))
  }
  catch {
    // ストレージが利用できなくても現在の確認結果は表示する。
  }
}

export function scanReviewReason(reason: string): string {
  switch (reason) {
    case 'ambiguous_title': return 'ゲーム本体を確認。カタログの作品・版が複数あります。'
    case 'ambiguous_launch_target': return 'ゲーム本体を確認。起動ファイルが複数あります。'
    case 'conflicting_evidence': return 'ゲーム本体を確認。作品名の情報が食い違っています。'
    case 'conflicting_title_variant': return 'ゲーム本体を確認。続編・版・追加の表記を確認してください。'
    case 'unverified_launcher_arguments': return 'ゲーム本体を確認。ショートカットの起動指定を確認してください。'
    case 'unavailable_launch_target': return 'ゲームデータを確認しましたが、起動ファイルを読み取れませんでした。'
    case 'existing_catalog_conflict': return '同じ保存先に別名の登録があります。既存登録を保持しました。'
    case 'existing_launch_preserved': return '別の起動先を検出しました。既存の起動先を保持しました。'
    case 'catalog_already_used': return '候補のカタログが別の登録に使われています。このゲームは統合せず、カタログ未設定で追加しました。'
    default: return 'ゲーム本体を確認。正式なカタログ名を特定できていません。'
  }
}
