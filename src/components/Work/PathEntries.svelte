<script lang='ts'>
  import ButtonIcon from '@/components/UI/ButtonIcon.svelte'
  import CopyButton from '@/components/UI/CopyButton.svelte'
  import { commandOpenFolder } from '@/lib/command'

  interface PathItem {
    label: string
    path?: string | null
  }

  interface Props {
    items: PathItem[]
  }

  const { items }: Props = $props()

  const openPath = async (path?: string | null) => {
    if (!path) {
      return
    }
    await commandOpenFolder(path)
  }

  const rowClass = 'flex min-w-0 items-center gap-2 rounded px-2 py-1'
  const valueClass = 'truncate min-w-0 flex-1 select-text text-(body2 text-secondary)'
</script>

<div class='grid grid-cols-[max-content_minmax(0,1fr)] gap-x-4'>
  {#each items as item}
    <div class='self-center whitespace-nowrap text-(body2 text-primary)'>
      {item.label}
    </div>
    <div class='min-w-0'>
      {#if item.path}
        <div class={rowClass}>
          <div class={valueClass} title={item.path}>
            {item.path}
          </div>
          <div class='flex shrink-0 items-center gap-1'>
            <CopyButton value={item.path} label={`${item.label}の場所をコピー`} />
            <ButtonIcon
              icon='i-material-symbols-folder-open-rounded'
              ariaLabel={`${item.label}のフォルダを開く`}
              variant='invisible'
              onclick={() => openPath(item.path)}
              tooltip={{ content: '開く' }}
            />
          </div>
        </div>
      {:else}
        <div class={rowClass}>
          <div class={valueClass}>
            未設定
          </div>
        </div>
      {/if}
    </div>
  {/each}
</div>
