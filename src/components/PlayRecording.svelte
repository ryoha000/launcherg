<script lang='ts'>
  import { useRecording, useSaveRecording } from '@/lib/data/queries/play'

  const setting = useRecording()
  const save = useSaveRecording()
</script>

<section class='border border-border-primary rounded-xl bg-bg-secondary p-4'>
  <div class='flex items-center justify-between gap-3'>
    <h2 class='font-medium'>プレイ時間を自動で記録する</h2>
    <button
      role='switch' aria-checked={!!$setting.data} aria-label='プレイ時間を自動で記録する'
      disabled={!$setting.isSuccess || $save.isPending}
      onclick={() => $save.mutate(!$setting.data)}
    ><span></span></button>
  </div>
  <p class='mt-2 text-(body2 text-secondary) leading-relaxed'>オンにすると、次にLaunchergからゲームを起動したときに計測用のプロセスが動きます。Launchergを閉じても計測を続け、ゲーム終了後に自動で停止します。記録はこのPCにだけ保存します。</p>
  {#if $save.isError || $setting.isError}
    <p role='alert' class='mt-2 text-accent-error'>設定を{$save.isError ? '保存' : '取得'}できませんでした。{#if $setting.isError}<button onclick={() => $setting.refetch()}>再試行</button>{/if}</p>
  {/if}
</section>

<style>
  [role=switch] { flex: none; width: 40px; padding: 3px; border-radius: 20px; background: #535d69; }
  [role=switch] span { display: block; border-radius: 50%; background: white; height: 16px; width: 16px; transition: transform 120ms; }
  [role=switch][aria-checked=true] { background: #248858; }
  [role=switch][aria-checked=true] span { transform: translateX(18px); }
</style>
