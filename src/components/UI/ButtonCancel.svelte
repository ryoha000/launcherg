<script lang='ts'>
  interface Props {
    icon?: string
    ariaLabel?: string
    disabled?: boolean
    onclick?: (e: Event) => void
  }

  const { icon = 'i-iconoir-cancel', ariaLabel = 'Cancel', disabled, onclick }: Props = $props()
</script>

<button
  {onclick}
  type='button'
  tabindex={-1}
  class='ml-auto h-5 w-5 {icon} flex-shrink-0 color-text-tertiary transition-all hover:color-text-primary'
  {disabled}
  aria-label={ariaLabel}
></button>
