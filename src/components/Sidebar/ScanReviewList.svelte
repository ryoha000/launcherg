<script lang='ts'>
  import type { ScanReview } from './scanReviews'
  import { goto } from '@mateothegreat/svelte5-router'
  import Button from '@/components/UI/Button.svelte'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { buildPath } from '@/store/tabs/schema'
  import { scanReviewReason } from './scanReviews'

  const { reviews, onopen }: { reviews: ScanReview[], onopen?: () => void } = $props()
  function openWork(review: ScanReview) {
    if (!review.workId)
      return
    onopen?.()
    void goto(`${buildPath(ROUTE_REGISTRY.find(r => r.kind === 'works')!, review.workId)}?${new URLSearchParams({ gamename: review.title })}`)
  }
</script>

{#if reviews.length > 0}
  <div class='space-y-3'>
    <h3 class='font-medium'>ゲームの確認事項（{reviews.length}件）</h3>
    <p class='text-sm text-text-secondary'>カタログが未確定でも、本体を確認したゲームはライブラリに追加します。既存の登録は保持します。</p>
    <div class='max-h-80 overflow-auto space-y-3'>
      {#each reviews as review (review.key)}
        <div class='border border-border-primary rounded p-3 space-y-1'>
          <p class='font-medium'>{review.title}</p>
          <p class='text-xs text-text-secondary'>{review.registered ? 'ライブラリ登録済み' : '取り込み結果を確認中'}</p>
          <p class='text-sm'>{scanReviewReason(review.reason)}</p>
          {#if review.catalogs.length > 0}
            <p class='text-sm text-text-secondary'>候補：{review.catalogs.join(' / ')}</p>
          {/if}
          {#each review.launches as path (path)}
            <p class='break-all text-xs text-text-secondary'>{path}</p>
          {/each}
          {#if review.workId}<Button text='ライブラリで開く' onclick={() => openWork(review)} />{/if}
        </div>
      {/each}
    </div>
  </div>
{/if}
