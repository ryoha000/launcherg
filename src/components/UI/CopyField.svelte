<script lang='ts'>
  import CopyButton from '@/components/UI/CopyButton.svelte'

  const { value, label }: { value: string, label: string } = $props()
</script>

<div class='min-w-0 flex items-center gap-1 rounded bg-bg-secondary px-2 py-1'>
  <input
    {value}
    readonly
    aria-label={label}
    class='min-w-0 w-full border-0 bg-transparent text-(body2 text-secondary) font-mono focus-visible:(outline-2 outline-text-link outline)'
    onfocus={event => event.currentTarget.select()}
  />
  <CopyButton {value} label={`${label}をコピー`} />
</div>
