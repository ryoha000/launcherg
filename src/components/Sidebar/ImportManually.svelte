<script lang='ts'>
  import type { AllGameCacheOne } from '@/lib/types'
  import { toStore } from 'svelte/store'
  import InputPath from '@/components/UI/InputPath.svelte'
  import Modal from '@/components/UI/Modal.svelte'
  import { useCatalogSearchQuery, useGameCandidatesQuery } from '@/lib/data/queries/integrationActivity'
  import { parseCatalogSearch } from '@/lib/importManually'

  interface Props {
    isOpen: boolean
    withInputPath?: boolean
    cancelText?: string
    currentId?: number | null
    currentTitle?: string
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
    currentId,
    currentTitle = '',
    path = $bindable(''),
    errorMessage = '',
    busy = false,
    onconfirm,
    oncancel,
  }: Props = $props()

  const uid = $props.id()
  let input = $state('')
  let composing = $state(false)
  let settled = $state('')
  let active = $state(-1)
  let picked = $state<number>()
  let searchBox: HTMLInputElement
  const term = $derived(input.trim())
  const waiting = $derived(composing || term !== settled)
  const search = $derived(term ? parseCatalogSearch(term) : currentTitle.trim())
  const byFile = useGameCandidatesQuery(toStore(() => isOpen && !term ? path : ''))
  const byTitle = useCatalogSearchQuery(toStore(() => isOpen && !waiting ? search : null))

  $effect(() => {
    if (!isOpen) {
      input = ''
      composing = false
      picked = undefined
      active = -1
    }
  })

  $effect(() => {
    const value = term
    if (composing)
      return
    if (!value) {
      settled = ''
      return
    }
    const timer = setTimeout(() => settled = value, 200)
    return () => clearTimeout(timer)
  })

  const candidates = $derived.by(() => {
    if (waiting || !isOpen)
      return []
    const games = new Map<number, AllGameCacheOne>()
    for (const game of [...(!term ? $byFile.data ?? [] : []), ...($byTitle.data ?? [])]) {
      if (term || game.id !== currentId)
        games.set(game.id, game)
    }
    return [...games.values()]
  })
  const loading = $derived(waiting || $byTitle.isFetching || (!term && $byFile.isFetching))
  const failed = $derived($byTitle.isError || (!term && $byFile.isError))
  const selected = $derived(candidates.find(game => game.id !== currentId && game.id === (typeof search === 'number' ? search : picked)))
  const disabled = $derived(busy || !selected || (withInputPath && !path.trim()))

  function resetSelection() {
    active = -1
    picked = undefined
  }

  function choose(index: number) {
    const game = candidates[index]
    if (!game || game.id === currentId)
      return
    active = index
    picked = game.id
    searchBox.focus({ preventScroll: true })
  }

  function navigate(event: KeyboardEvent) {
    if (event.isComposing || composing || !candidates.length)
      return
    if (event.key === 'Enter') {
      event.preventDefault()
      choose(active < 0 ? 0 : active)
      return
    }
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp')
      return
    event.preventDefault()
    const count = candidates.length
    active = event.key === 'ArrowDown' ? (active + 1) % count : (active <= 0 ? count : active) - 1
    document.getElementById(`${uid}-game-${active}`)?.scrollIntoView({ block: 'nearest' })
  }

  function onConfirm() {
    if (disabled || !selected)
      return
    const file = withInputPath ? path.trim() : null
    const exe = file?.toLowerCase().endsWith('.exe')
    onconfirm?.(exe ? file : null, exe ? null : file, selected)
  }
</script>

<Modal
  {isOpen}
  onclose={() => (isOpen = false)}
  {oncancel}
  title={withInputPath ? '起動ファイルからゲームを追加' : 'カタログの紐付けを変更'}
  confirmText={withInputPath ? '追加する' : '変更する'}
  {cancelText}
  confirmDisabled={disabled}
  onconfirm={onConfirm}
>
  <div class='space-y-4'>
    {#if errorMessage}<p role='alert' class='text-accent-error'>{errorMessage}</p>{/if}
    {#if withInputPath}
      <InputPath
        {path}
        label='ゲームを起動するファイル（.exe）またはショートカット'
        placeholder='C:\game\Monkeys!!\Monkeys!!.exe'
        on:update={(e) => {
          path = e.detail.value
          if (!term)
            resetSelection()
        }}
      />
    {:else if currentId}
      <div class='flex items-center gap-3 rounded bg-bg-secondary px-3 py-2 text-body2'>
        <span class='shrink-0'>現在の紐付け</span>
        <span class='truncate text-text-secondary font-medium' title={currentTitle}>{currentTitle}</span>
        <span class='ml-auto shrink-0 text-caption'>ID {currentId}</span>
      </div>
    {/if}
    <div>
      <label for={uid} class='mb-1 block text-body font-medium'>作品を検索</label>
      <div class='flex items-center gap-2 border border-border-primary rounded bg-bg-secondary px-3 py-2 focus-within:border-accent-accent'>
        <span class='i-material-symbols-search h-5 w-5 shrink-0' aria-hidden='true'></span>
        <input
          id={uid}
          bind:this={searchBox}
          bind:value={input}
          role='combobox'
          aria-autocomplete='list'
          aria-expanded={candidates.length > 0}
          aria-controls='{uid}-results'
          aria-activedescendant={candidates[active] ? `${uid}-game-${active}` : undefined}
          autocomplete='off'
          placeholder='作品名、ErogameScapeのURLまたはID'
          class='min-w-0 flex-1 bg-transparent text-(body2 text-secondary) outline-none placeholder-text-primary'
          oncompositionstart={() => composing = true}
          oncompositionend={() => composing = false}
          oninput={resetSelection}
          onkeydown={navigate}
        />
        {#if input}
          <button
            class='i-material-symbols-cancel-outline-rounded h-5 w-5 shrink-0 color-text-primary hover:color-text-secondary'
            aria-label='検索をクリア'
            onclick={() => {
              input = ''
              resetSelection()
              searchBox.focus()
            }}
          ></button>
        {/if}
      </div>
    </div>
    <div>
      <div class='mb-2 flex items-center justify-between gap-2'>
        <h3 class='text-body2 font-medium'>{term ? '検索結果' : '作品の候補'}</h3>
        {#if candidates.length}
          <span class='text-caption'>↑ ↓ で移動 / Enter で選択</span>
        {/if}
      </div>
      <div class='results overflow-y-auto border border-border-primary rounded'>
        {#if !candidates.length}
          <p role='status' class='h-full flex items-center justify-center px-4 text-center text-body2'>
            {#if loading}
              検索中…
            {:else if search === null}
              ErogameScapeのゲーム情報ページのURLまたはIDを確認してください。
            {:else if failed}
              カタログを検索できませんでした。もう一度お試しください。
            {:else if term}
              該当する作品がありません。作品名の一部や別の表記で検索してください。
            {:else}
              作品名の一部を入力すると、候補が表示されます。
            {/if}
          </p>
        {/if}
        <div id='{uid}-results' role='listbox' aria-label='カタログの候補' hidden={!candidates.length}>
          {#each candidates as game, i (game.id)}
            <button
              id='{uid}-game-{i}'
              role='option'
              aria-selected={selected?.id === game.id}
              disabled={game.id === currentId}
              tabindex='-1'
              class='candidate w-full flex items-center gap-3 bg-transparent p-2 text-left hover:bg-bg-secondary'
              class:active={active === i}
              onclick={() => choose(i)}
            >
              <span class='relative h-12 w-14 flex shrink-0 items-center justify-center overflow-hidden rounded bg-bg-tertiary'>
                <span class='i-material-symbols-image-outline-rounded h-5 w-5' aria-hidden='true'></span>
                {#if game.thumbnailUrl?.startsWith('https://')}
                  <img src={game.thumbnailUrl} alt='' loading='lazy' referrerpolicy='no-referrer' class='absolute inset-0 h-full w-full bg-bg-tertiary object-contain' onerror={e => e.currentTarget.setAttribute('hidden', '')} />
                {/if}
              </span>
              <span class='min-w-0 flex-1'>
                <span class='line-clamp-2 break-words text-(body2 text-secondary) font-medium' title={game.gamename}>{game.gamename}</span>
                <span class='text-caption'>ID {game.id}</span>
              </span>
              {#if game.id === currentId}
                <span class='shrink-0 text-caption'>紐付け中</span>
              {:else if selected?.id === game.id}
                <span class='i-material-symbols-check-circle-rounded mr-2 h-5 w-5 shrink-0 color-[#93b6ff]' aria-hidden='true'></span>
              {/if}
            </button>
          {/each}
        </div>
      </div>
    </div>
  </div>
</Modal>

<style>
  .results { height: clamp(9rem, 33vh, 20rem); }
  .candidate + .candidate { border-top: 1px solid #373e47; }
  .candidate.active { outline: 1px solid #779bec; outline-offset: -1px; }
  .candidate[aria-selected='true'] { background: #283d5d; }
</style>
