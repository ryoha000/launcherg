<script lang='ts'>
  import Button from '@/components/UI/Button.svelte'
  import { ratingError, ratingProfile, syncingRatings, syncRatings, unlinkRatings } from '@/lib/data/queries/ratings'

  let username = $state($ratingProfile?.username ?? '')
</script>

<section class='space-y-3'>
  <h2 class='font-medium'>批評空間と連携</h2>
  <p class='text-(body2 text-secondary)'>公開されている点数と一言感想をこの端末に保存します。自動同期は失敗時も含めて24時間に1回までです。プレイ記録のカレンダーは保存済みの感想を表示します。おすすめに使う公開統計は別途取得し、所持作品との照合は端末内で行います。</p>
  <form class='flex flex-wrap items-center gap-2' onsubmit={(event) => {
    event.preventDefault()
    void syncRatings(username)
  }}>
    <input class='h-8 min-w-0 flex-1 border border-border-primary rounded bg-bg-secondary px-3 text-body2' bind:value={username} placeholder='批評空間のユーザー名' aria-label='批評空間のユーザー名' disabled={$syncingRatings} />
    <Button type='submit' variant='success' text={$syncingRatings ? '同期中…' : $ratingProfile?.username === username.trim() ? '今すぐ同期' : '連携する'} disabled={!username.trim() || $syncingRatings} />
    {#if $ratingProfile}
      <Button type='button' variant='invisible' text='連携を解除' disabled={$syncingRatings} onclick={() => {
        unlinkRatings()
        username = ''
      }} />
    {/if}
  </form>
  {#if $ratingProfile}
    <p role='status' class='text-(body2 text-secondary)'>{$ratingProfile.username} · {$ratingProfile.ratings.length}本 · 最終同期 {new Date($ratingProfile.updated).toLocaleString('ja-JP')}</p>
    {#if $ratingProfile.writersIncomplete}<p class='text-(body2 text-secondary)'>シナリオ担当の情報を一部取得できませんでした。次回の同期で再取得します。</p>{/if}
  {/if}
  {#if $ratingError}<p role='alert' class='text-(body2 accent-error)'>{$ratingError}</p>{/if}
</section>
