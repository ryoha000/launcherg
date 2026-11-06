<script lang='ts'>
  import type { AllGameCacheOne } from '@/lib/types'

  import { writable } from 'svelte/store'
  import Input from '@/components/UI/Input.svelte'
  import InputPath from '@/components/UI/InputPath.svelte'
  import Modal from '@/components/UI/Modal.svelte'
  import { useGameCandidatesQuery } from '@/lib/data/queries/integrationActivity'
  import { useImportManually } from '@/lib/importManually'

  interface Props {
    isOpen: boolean
    withInputPath?: boolean
    cancelText?: string
    idInput?: string
    path?: string
    errorMessage?: string
    busy?: boolean
    allowWithoutCatalog?: boolean
    onconfirmWithoutCatalog?: (path: string) => void
    onconfirm?: (exePath: string | null, lnkPath: string | null, gameCache: AllGameCacheOne) => void
    oncancel?: () => void
  }

  let {
    isOpen = $bindable(),
    withInputPath = true,
    cancelText = 'キャンセル',
    idInput = $bindable(''),
    path = $bindable(''),
    errorMessage = '',
    busy = false,
    allowWithoutCatalog = false,
    onconfirmWithoutCatalog,
    onconfirm,
    oncancel,
  }: Props = $props()

  const pathStore = writable(path)
  $effect(() => pathStore.set(path))
  const candidateQuery = useGameCandidatesQuery(pathStore)
  const candidates = $derived($candidateQuery.data ?? [])
  const clickCandidate = (id: number) => {
    idInput = `${id}`
  }

  const { getNewWorkByInputs } = useImportManually()
  const onConfirm = async () => {
    if (!idInput.trim() && allowWithoutCatalog) {
      onconfirmWithoutCatalog?.(path)
      return
    }
    const val = await getNewWorkByInputs(idInput, path)
    if (val) {
      onconfirm?.(val.exePath, val.lnkPath, val.gameCache)
    }
  }
</script>

<Modal
  {isOpen}
  onclose={() => (isOpen = false)}
  {oncancel}
  title={withInputPath ? '起動ファイルからゲームを追加' : 'カタログの紐付けを変更'}
  confirmText={withInputPath ? '追加する' : '変更する'}
  {cancelText}
  confirmDisabled={busy || (!idInput && !allowWithoutCatalog) || (!path && withInputPath)}
  onconfirm={onConfirm}
>
  <div class='space-y-4'>
    {#if errorMessage}<p role='alert' class='text-text-error'>{errorMessage}</p>{/if}
    {#if withInputPath}
      <InputPath
        {path}
        label='ゲームを起動するファイル（.exe）またはショートカット'
        placeholder='C:\game\Monkeys!!\Monkeys!!.exe'
        on:update={e => (path = e.detail.value)}
      />
    {/if}
    <div class='space-y-2'>
      <Input
        bind:value={idInput}
        label={`ErogameScapeのゲーム情報ページのURLまたはID${allowWithoutCatalog ? '（任意）' : ''}`}
        placeholder='例：17909 または https://erogamescape.dyndns.org/~ap2/ero/toukei_kaiseki/game.php?game=17909'
        on:update={e => (idInput = e.detail.value)}
      />
      <p class='text-(body2 text-secondary)'>{allowWithoutCatalog ? '未入力でも、起動ファイルの名前で追加できます。カタログは追加後に設定できます。' : '候補から選ぶか、ErogameScapeのゲーム情報ページのURLを入力してください。'}</p>
      {#if candidates.length !== 0}
        <div class='pl-2 space-y-1'>
          <h4 class='mb-1 text-(body text-primary) font-medium'>このファイルに該当するゲームの候補</h4>
          <div class='w-full'>
            {#each candidates as [id, gamename] (id)}
              <button
                class={`rounded hover:bg-bg-button-hover transition-all px-4 block max-w-full ${
                  idInput === `${id}` ? 'bg-bg-button' : 'bg-inherit'
                }`}
                onclick={() => clickCandidate(id)}
              >
                <div
                  class='overflow-ellipsis w-full overflow-hidden whitespace-nowrap text-(left body2 text-secondary)'
                >
                  {gamename}
                </div>
              </button>
            {/each}
          </div>
        </div>
      {/if}
    </div>
  </div>
</Modal>
