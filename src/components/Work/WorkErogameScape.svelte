<script lang='ts'>
  import { onMount } from 'svelte'
  import { get } from 'svelte/store'
  import WorkLayout from '@/components/Work/WorkLayout.svelte'
  import { useWorkDetailsByWorkIdQuery, useWorkInformationQuery, useWorkOriginalImageQuery } from '@/lib/data/queries/workDetails'
  import { useEvent } from '@/lib/event'

  interface Props {
    workId: string
    autoPlay?: boolean
  }

  const { workId, autoPlay = false }: Props = $props()

  const workDetailQuery = useWorkDetailsByWorkIdQuery(workId)
  const originalImageQuery = useWorkOriginalImageQuery(workId)
  const appEvent = useEvent()
  const workInformationQuery = useWorkInformationQuery(workDetailQuery)

  onMount(() => {
    void appEvent.startListen('appSignal:refetchWork', ({ event }) => {
      if (event.type !== 'refetchWork')
        return

      const query = get(workDetailQuery)
      const current = query.data
      if (!current || current.id !== event.payload.workId)
        return

      void query.refetch()
    })

    return () => {
      appEvent.stopAll()
    }
  })
</script>

<div class='h-full w-full overflow-x-hidden overflow-y-auto'>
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
