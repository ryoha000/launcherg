<script lang='ts'>
  import type { AllGameCacheOne } from '@/lib/types'

  import { run } from 'svelte/legacy'
  import Input from '@/components/UI/Input.svelte'
  import InputPath from '@/components/UI/InputPath.svelte'
  import Modal from '@/components/UI/Modal.svelte'
  import { commandGetGameCandidates } from '@/lib/command'
  import { useImportManually } from '@/lib/importManually'

  interface Props {
    isOpen: boolean
    withInputPath?: boolean
    cancelText?: string
    idInput?: string
    path?: string
    errorMessage?: string
    busy?: boolean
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
    onconfirm,
    oncancel,
  }: Props = $props()

  let candidates: [number, string][] = $state([])
  run(() => {
    (async () => {
      if (!path) {
        candidates = []
        return
      }
      candidates = await commandGetGameCandidates(path)
    })()
  })
  const clickCandidate = (id: number) => {
    idInput = `${id}`
  }

  const { getNewWorkByInputs } = useImportManually()
  const onConfirm = async () => {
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
  title='起動ファイルからゲームを追加'
  confirmText='追加する'
  {cancelText}
  confirmDisabled={busy || !idInput || (!path && withInputPath)}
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
        label='ErogameScapeのゲーム情報ページのURLまたはID'
        placeholder='例：17909 または https://erogamescape.dyndns.org/~ap2/ero/toukei_kaiseki/game.php?game=17909'
        on:update={e => (idInput = e.detail.value)}
      />
      <p class='text-(body2 text-secondary)'>ゲーム名などを登録するために使います。候補から選ぶか、ErogameScapeのゲーム情報ページのURLを入力してください。</p>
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
