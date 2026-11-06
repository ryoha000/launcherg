<script lang='ts'>
  import type { Props as TippyOption } from 'tippy.js'

  import type { Variant } from '@/components/UI/button'
  import ButtonBase from '@/components/UI/ButtonBase.svelte'

  interface Props {
    leftIcon?: string
    rightIcon?: string
    appendClass?: string
    text?: string
    ariaLabel?: string
    type?: 'button' | 'submit' | undefined
    tooltip?: Partial<TippyOption> | undefined
    variant?: Variant
    disabled?: boolean
    wrappable?: boolean
    onclick?: (e: Event) => void
    small?: boolean
  }

  const {
    leftIcon = '',
    rightIcon = '',
    appendClass = '',
    text = '',
    ariaLabel = undefined,
    type = undefined,
    tooltip = undefined,
    variant = 'normal',
    disabled = false,
    wrappable = false,
    onclick,
    small = false,
  }: Props = $props()

  const iconSizeClass = 'w-4 h-4'

  const iconVarinatClass = $derived.by(() => {
    if (variant === 'success' || variant === 'accent-fill') {
      return 'color-text-white'
    }
    return 'color-ui-tertiary'
  })
</script>

<ButtonBase
  appendClass={`${appendClass} ${
    wrappable ? '' : (small ? 'h-7' : 'h-8')
  } px-3 gap-2 flex items-center`}
  {variant}
  {type}
  {tooltip}
  {disabled}
  {onclick}
  {ariaLabel}
>
  {#if leftIcon}
    <div class={`${iconVarinatClass} ${iconSizeClass} ${leftIcon}`}></div>
  {/if}
  {#if text}
    <div
      class={`text-body2 font-medium ${wrappable ? '' : 'whitespace-nowrap'}`}
    >
      {text}
    </div>
  {/if}
  {#if rightIcon}
    <div class={`${iconVarinatClass} ${iconSizeClass} ${rightIcon}`}></div>
  {/if}
</ButtonBase>
