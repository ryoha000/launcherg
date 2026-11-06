<script lang='ts'>
  import type { WorkDetailsVm } from '@/lib/command'
  import InstallationStatus from '@/components/InstallationStatus.svelte'
  import WaitingInstallation from '@/components/WaitingInstallation.svelte'
  import { useIntegrationActivityQuery } from '@/lib/data/queries/integrationActivity'
  import { waitingInstallations } from '@/store/gameAdd'

  const { workDetail }: { workDetail: WorkDetailsVm } = $props()
  const activity = useIntegrationActivityQuery()
  const waiting = $derived($waitingInstallations.find(w => w.workId === workDetail.id))
  const job = $derived($activity.data?.jobs.find(j => j.store === 'DMM' ? j.storeId === workDetail.dmm?.storeId : j.storeId === workDetail.dlsite?.storeId))
</script>
{#if waiting}<WaitingInstallation request={waiting} />
{:else if job}<InstallationStatus {job} />{/if}
