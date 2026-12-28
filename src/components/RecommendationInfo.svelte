<script lang='ts'>
  import ButtonIcon from '@/components/UI/ButtonIcon.svelte'

  const { threshold }: { threshold: number } = $props()
</script>

<ButtonIcon
  icon='i-material-symbols-info-outline-rounded'
  iconClass='text-text-secondary'
  ariaLabel='おすすめの選び方'
  variant='invisible'
  tooltip={{
    theme: 'recommendation',
    placement: 'bottom',
    maxWidth: 350,
    content: [
      '未評価・未起動の所持作品が対象です。批評空間の中央値と票数に、同じブランド・脚本・シリーズでのあなたの評価と中央値の差を反映します。',
      `ブランドや脚本の評価の基準は現在${threshold.toFixed(1)}点です。似た作品を探すときは、よくある特徴（POV）よりも、珍しい特徴の組み合わせを重視します。`,
      '上位では同じシリーズの作品を離し、中央値が控えめでも好みに合いそうな作品を織り交ぜます。',
    ].join('\n\n'),
  }}
/>

<style>
  :global(.tippy-box[data-theme~='recommendation'] .tippy-content) {
    padding: 12px 14px;
    font-size: 13px;
    line-height: 1.6;
    white-space: pre-line;
  }
</style>
