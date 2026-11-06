<script lang='ts'>
  import { onDestroy } from 'svelte'
  import { get } from 'svelte/store'
  import ButtonIcon from '@/components/UI/ButtonIcon.svelte'
  import { useCopyTextMutation } from '@/lib/data/queries/clipboard'

  const { value, label }: { value: string, label: string } = $props()
  const copy = useCopyTextMutation()
  let feedback = $state<'idle' | 'copied' | 'error'>('idle')
  let resetTimer: ReturnType<typeof setTimeout> | undefined
  const message = $derived(feedback === 'copied' ? 'コピーしました' : feedback === 'error' ? 'コピーできませんでした。文字列を選択してCtrl+Cでコピーしてください。' : '')
  async function copyValue() {
    if (get(copy).isPending)
      return
    clearTimeout(resetTimer)
    feedback = 'idle'
    try {
      await get(copy).mutateAsync(value)
      feedback = 'copied'
      resetTimer = setTimeout(() => feedback = 'idle', 2000)
    }
    catch {
      feedback = 'error'
    }
  }
  onDestroy(() => clearTimeout(resetTimer))
</script>

<ButtonIcon
  icon={feedback === 'copied' ? 'i-material-symbols-check-rounded' : feedback === 'error' ? 'i-material-symbols-error-outline-rounded' : 'i-material-symbols-content-copy-outline-rounded'}
  iconClass={feedback === 'copied' ? 'text-accent-success' : feedback === 'error' ? 'text-accent-error' : 'text-text-secondary'}
  ariaLabel={label}
  tooltip={{ content: message || label }}
  variant='invisible'
  onclick={copyValue}
/>
<span class='sr-only' role='status' aria-live='polite' aria-atomic='true'>{message}</span>
