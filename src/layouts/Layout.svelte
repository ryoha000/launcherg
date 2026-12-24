<script lang='ts'>
  import { goto } from '@mateothegreat/svelte5-router'
  import GameAdd from '@/components/GameAdd.svelte'
  import InstallationCenter from '@/components/InstallationCenter.svelte'
  import InstallDialog from '@/components/InstallDialog.svelte'
  import Sidebar from '@/components/Sidebar/Sidebar.svelte'
  import ATabList from '@/components/Tab/ATabList.svelte'
  import Button from '@/components/UI/Button.svelte'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { buildPath } from '@/store/tabs/schema'

  interface Props {
    children?: import('svelte').Snippet
  }

  const { children }: Props = $props()
</script>

<div data-popover-boundary class='grid grid-cols-[min-content_1fr] h-full w-full overflow-hidden'>
  <Sidebar />
  <div
    class='grid grid-(rows-[min-content_min-content_1fr]) h-full min-h-0 min-w-0 overflow-hidden'
  >
    <ATabList />
    <div class='flex items-center justify-end gap-2 border-b border-border-primary px-3 py-2'>
      <InstallationCenter />
      <Button text='ヘルプ' leftIcon='i-material-symbols-help-outline-rounded' onclick={() => goto(buildPath(ROUTE_REGISTRY.find(r => r.kind === 'help')!))} />
    </div>
    <div class='h-full min-h-0 min-w-0 w-full'>
      {@render children?.()}
    </div>
  </div>
</div>
<GameAdd />
<InstallDialog />
