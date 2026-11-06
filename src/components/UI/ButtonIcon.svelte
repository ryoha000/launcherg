<script lang='ts'>
  import type { Props as TippyOption } from 'tippy.js'
  import type { Variant } from '@/components/UI/button'
  import ButtonBase from '@/components/UI/ButtonBase.svelte'

  interface Props {
    icon: string
    ariaLabel?: string
    variant?: Variant
    iconClass?: string
    disabled?: boolean
    tooltip?: Partial<TippyOption> | undefined
    onclick?: (event: Event) => void
  }

  const { icon, ariaLabel, variant = 'normal', iconClass = 'color-ui-tertiary', disabled = false, tooltip = undefined, onclick }: Props = $props()
</script>

<ButtonBase appendClass='h-8 w-8 shrink-0 flex items-center justify-center focus-visible:(outline outline-2 outline-offset-2 outline-text-link)' type='button' {ariaLabel} {variant} {disabled} {tooltip} {onclick}>
  <div class='h-4 w-4 {iconClass} {icon}' aria-hidden='true'></div>
</ButtonBase>
