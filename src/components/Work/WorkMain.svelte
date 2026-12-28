<script lang='ts'>
  import type { WorkDetailsVm } from '@/lib/command'
  import type { Work } from '@/lib/types'
  import LinkButton from '@/components/UI/LinkButton.svelte'
  import Table from '@/components/UI/Table.svelte'
  import Actions from '@/components/Work/Actions.svelte'
  import LinkToSidebar from '@/components/Work/LinkToSidebar.svelte'
  import WorkRecord from '@/components/Work/WorkRecord.svelte'
  import { ratingsById } from '@/lib/data/queries/ratings'
  import { EROGAMESCAPE_BASE_URL } from '@/lib/erogamescape'
  import { seiya } from '@/store/seiya'

  interface Props {
    workDetail: WorkDetailsVm
    workInformation: Work | undefined
    autoPlay?: boolean
  }

  const { workDetail, workInformation, autoPlay = false }: Props = $props()

  const rating = $derived($ratingsById.get(workDetail.erogamescapeId ?? -1))
  const title = $derived(workDetail.title)
  const seiyaUrlPromise = $derived(seiya.getUrl(title).catch(() => ''))
  const summaryValue = $derived([
    {
      label: 'ブランド',
      value: workInformation?.brandName ?? '不明',
      component: LinkToSidebar,
    },
    { label: '発売日', value: workInformation?.sellday ?? '不明' },
    { label: '平均プレイ時間（ErogameScape）', value: `${workInformation?.statistics.playTime ?? '不明'}` },
    { label: '中央値', value: `${workInformation?.statistics.median ?? rating?.median ?? '不明'}` },
    ...(rating ? [{ label: '自分の点数', value: `${rating.score}点` }] : []),
    { label: 'データ数', value: `${workInformation?.statistics.count ?? '不明'}` },
  ])
</script>

<div class='max-w-full space-y-4'>
  <div class='text-(h1 text-primary) font-bold'>{workDetail.title}</div>
  <Actions {workDetail} id={workDetail.id} autoPlay={autoPlay} />
  {#if !workDetail.isHidden}
    {#key workDetail.id}<WorkRecord id={workDetail.id} lastPlayAt={workDetail.lastPlayAt} />{/key}
  {/if}
  <div class='flex items-center'>
    {#if workInformation?.officialHomePage}<LinkButton href={workInformation.officialHomePage} text='公式サイト' withIcon />{/if}
    {#if workInformation?.erogamescapeId}
      <LinkButton
        href='{EROGAMESCAPE_BASE_URL}/game.php?game={workInformation.erogamescapeId}'
        text='ErogameScape'
        withIcon
      />
    {/if}
    {#await seiyaUrlPromise then url}
      {#if url}<LinkButton href={url} text='誠也の部屋' withIcon />{/if}
    {/await}
  </div>
  <Table title='作品情報' rows={summaryValue} />
  {#if rating?.comment}
    <section class='border-l-2 border-[#81ddbe] pl-3 text-body2'>
      <h2 class='mb-1 text-text-secondary'>自分の一言感想 {rating.date}</h2>
      <p class='whitespace-pre-wrap break-words text-text-primary'>{rating.comment}</p>
    </section>
  {/if}
</div>
