<script lang='ts'>
  import WorkLayout from '@/components/Work/WorkLayout.svelte'
  import { useWorkDetailsByWorkIdQuery, useWorkInformationQuery, useWorkOriginalImageQuery } from '@/lib/data/queries/workDetails'

  interface Props {
    workId: string
    autoPlay?: boolean
  }

  const { workId, autoPlay = false }: Props = $props()

  const workDetailQuery = useWorkDetailsByWorkIdQuery(workId)
  const originalImageQuery = useWorkOriginalImageQuery(workId)
  const workInformationQuery = useWorkInformationQuery(workDetailQuery)
</script>

<div class='[scrollbar-gutter:stable] h-full w-full overflow-x-hidden overflow-y-auto'>
  <div class='min-h-0 w-full flex justify-center'>
    {#if $workDetailQuery.data}
      <WorkLayout
        workDetail={$workDetailQuery.data}
        originalPath={$originalImageQuery.isPending ? undefined : $originalImageQuery.data ?? null}
        workInformation={$workInformationQuery.data ?? undefined}
        {autoPlay}
      />
    {:else}
      <div class='h-full w-full flex items-center justify-center'>
        <span class='text-gray-500'>Loading...</span>
      </div>
    {/if}
  </div>
</div>
