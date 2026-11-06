<script lang='ts'>
  import type { ScanReview } from './scanReviews'
  import { scanReviewReason } from './scanReviews'

  const { reviews }: { reviews: ScanReview[] } = $props()
</script>

{#if reviews.length > 0}
  <div class='space-y-3'>
    <h3 class='font-medium'>確認が必要なゲーム（{reviews.length}件）</h3>
    <p class='text-sm text-text-secondary'>本体を確認したゲームです。カタログや起動先が確定するまで自動登録を保留しています。既存の登録は保持しています。</p>
    <div class='max-h-80 overflow-auto space-y-3'>
      {#each reviews as review (review.key)}
        <div class='border border-border-primary rounded p-3 space-y-1'>
          <p class='font-medium'>{review.title}</p>
          <p class='text-sm'>{scanReviewReason(review.reason)}</p>
          {#if review.catalogs.length > 0}
            <p class='text-sm text-text-secondary'>候補：{review.catalogs.join(' / ')}</p>
          {/if}
          {#each review.launches as path (path)}
            <p class='break-all text-xs text-text-secondary'>{path}</p>
          {/each}
        </div>
      {/each}
    </div>
  </div>
{/if}
