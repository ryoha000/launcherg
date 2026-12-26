<script lang='ts'>
  import type { InstallationJob } from '@/lib/command'
  import { downloadPercent } from '@/lib/installation'

  const { job }: { job: InstallationJob } = $props()
  const percent = $derived(downloadPercent(job))
</script>

<div class='min-w-0 w-full space-y-1.5'>
  <div class='flex items-center justify-between gap-1 text-(body3 text-secondary) leading-4'>
    <span>ダウンロード中</span>
    {#if percent !== null}
      <span class='text-[#ccbcff] font-semibold tabular-nums'>{percent}%</span>
    {/if}
  </div>
  {#if percent !== null}
    <div
      role='progressbar'
      aria-label='ダウンロードの進み具合'
      aria-valuemin='0'
      aria-valuemax='100'
      aria-valuenow={percent}
      class='h-1 overflow-hidden rounded-full bg-border-primary'
    >
      <div class='h-full rounded-full bg-[#b5a4e9] motion-safe:(transition-[width] duration-200)' style:width={`${percent}%`}></div>
    </div>
  {:else}
    <div class='h-1 overflow-hidden rounded-full bg-border-primary' aria-hidden='true'>
      <div class='indeterminate h-full w-1/3 rounded-full bg-[#b5a4e9]'></div>
    </div>
  {/if}
</div>

<style>
  @media (prefers-reduced-motion: no-preference) {
    .indeterminate { animation: move 1.5s ease-in-out infinite alternate; }
  }
  @keyframes move {
    to { transform: translateX(200%); }
  }
</style>
