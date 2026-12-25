<script lang='ts'>
  import { fetchHostLogMessage } from '@/lib/data/queries/hostLogs'

  const { id, preview }: { id: number, preview: string } = $props()
  let expanded = $state(false)
</script>

<button
  type='button'
  class='mb-1 text-(sm text-secondary) underline underline-offset-2 hover:text-(text-primary)'
  aria-expanded={expanded}
  onclick={() => expanded = !expanded}
>
  {expanded ? '全文を閉じる' : '全文を表示'}
</button>
{#if expanded}
  {#await fetchHostLogMessage(id)}
    <div role='status'>読み込み中…</div>
  {:then message}
    {#if message == null}
      <div role='status'>ログが見つかりません。</div>
    {:else}
      <textarea
        class='w-full resize-y border border-(border-primary) rounded bg-(bg-primary) p-2 text-(sm text-primary) font-mono'
        aria-label={`ログ #${id} の全文`}
        rows={9}
        spellcheck={false}
        readonly
        value={message}
      ></textarea>
    {/if}
  {:catch}
    <div role='alert'>ログの全文を取得できませんでした。</div>
  {/await}
{:else}
  <div class='whitespace-pre-wrap break-words text-(sm text-primary) font-mono'>{preview}…</div>
{/if}
