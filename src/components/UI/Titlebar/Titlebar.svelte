<script lang='ts'>
  import { onMount } from 'svelte'
  import InstallationCenter from '@/components/InstallationCenter.svelte'
  import TabletCenter from '@/components/Tablet/TabletCenter.svelte'
  import ControlButton from '@/components/UI/Titlebar/ControlButton.svelte'
  import Close from '@/components/UI/Titlebar/Icons/Close.svelte'
  import Maximize from '@/components/UI/Titlebar/Icons/Maximize.svelte'
  import MaximizeRestore from '@/components/UI/Titlebar/Icons/MaximizeRestore.svelte'
  import Minimize from '@/components/UI/Titlebar/Icons/Minimize.svelte'
  import { useWindow } from '@/components/UI/Titlebar/window.svelte'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { navigateToTab } from '@/router/navigation'
  import { buildPath } from '@/store/tabs/schema'

  const { isMaximized, isFocused, initialize, cleanup, minimize, close, toggleMaximize } = useWindow()

  const helpPath = buildPath(ROUTE_REGISTRY.find(r => r.kind === 'help')!)
  const bestPath = buildPath(ROUTE_REGISTRY.find(r => r.kind === 'my-best')!)
  const historyPath = buildPath(ROUTE_REGISTRY.find(r => r.kind === 'play-history')!)
  const settingsPath = buildPath(ROUTE_REGISTRY.find(r => r.kind === 'settings')!)

  onMount(() => {
    initialize()
    return () => {
      cleanup()
    }
  })
</script>

<div class='z-999 grid grid-cols-[minmax(0,1fr)_auto] h-8 min-w-0 items-center bg-[#202020] text-(text-primary)'>
  <div data-tauri-drag-region class='h-full'></div>
  <div class='ml-auto h-full flex items-center'>
    <InstallationCenter />
    <TabletCenter />
    <button class='tool' title='マイベスト' aria-label='マイベスト' onclick={() => navigateToTab(bestPath)}>
      <span class='i-material-symbols-trophy-outline-rounded h-5 w-5' aria-hidden='true'></span>
    </button>
    <button class='tool' title='プレイ記録' aria-label='プレイ記録' onclick={() => navigateToTab(historyPath)}>
      <span class='i-material-symbols-bar-chart-rounded h-5 w-5' aria-hidden='true'></span>
    </button>
    <button class='tool' title='ヘルプ' aria-label='ヘルプ' onclick={() => navigateToTab(helpPath)}>
      <span class='i-material-symbols-help-outline-rounded h-5 w-5' aria-hidden='true'></span>
    </button>
    <button class='tool' title='設定' aria-label='設定' onclick={() => navigateToTab(settingsPath)}>
      <span class='i-material-symbols-settings-outline-rounded h-5 w-5' aria-hidden='true'></span>
    </button>
    <ControlButton variant='normal' isFocused={isFocused()} onclick={minimize}>
      <Minimize />
    </ControlButton>
    <ControlButton variant='normal' isFocused={isFocused()} onclick={toggleMaximize}>
      {#if isMaximized()}
        <MaximizeRestore />
      {:else}
        <Maximize />
      {/if}
    </ControlButton>
    <ControlButton variant='danger' isFocused={isFocused()} onclick={close}>
      <Close />
    </ControlButton>
  </div>
</div>

<style>
  .tool {
    display: grid;
    place-items: center;
    width: 1.875rem;
    height: 1.75rem;
    color: #cdd9e5;
    background: transparent;
    border-radius: 4px;
  }
  .tool:hover { background: #ffffff16; }
</style>
