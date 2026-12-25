<script lang='ts'>
  interface Props {
    label: string
    enabled: boolean
    onclick: () => void
  }

  const { label, enabled, onclick }: Props = $props()
</script>

<button
  class='shrink-0 whitespace-nowrap border border-(border-primary solid) rounded-2xl p-(x-4 y-1) text-body3 font-medium transition-colors hover:border-border-button-hover'
  class:bg-bg-primary={!enabled}
  class:text-text-primary={!enabled}
  class:hover:bg-bg-button-hover={!enabled}
  class:hover:text-text-secondary={!enabled}
  class:bg-text-primary={enabled}
  class:text-bg-primary={enabled}
  class:hover:bg-text-secondary={enabled}
  aria-pressed={enabled}
  {onclick}
>
  {label}
</button>
