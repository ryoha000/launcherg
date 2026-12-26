<script lang='ts'>
  import GameAdd from '@/components/GameAdd.svelte'
  import InstallDialog from '@/components/InstallDialog.svelte'
  import Sidebar from '@/components/Sidebar/Sidebar.svelte'
  import ATabList from '@/components/Tab/ATabList.svelte'

  interface Props {
    children?: import('svelte').Snippet
  }

  const { children }: Props = $props()
</script>

<div data-popover-boundary class='grid grid-cols-[min-content_1fr] h-full w-full overflow-hidden'>
  <Sidebar />
  <div
    class='grid grid-(rows-[min-content_1fr]) h-full min-h-0 min-w-0 overflow-hidden'
  >
    <ATabList />
    <div class='h-full min-h-0 min-w-0 w-full'>
      {@render children?.()}
    </div>
  </div>
</div>
<GameAdd />
<InstallDialog />
