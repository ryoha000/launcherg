<script lang='ts'>
  import type { TabletGame, TabletOrder } from '@/lib/command'
  import { untrack } from 'svelte'
  import Button from '@/components/UI/Button.svelte'
  import Modal from '@/components/UI/Modal.svelte'
  import { refreshTabletEdits, useTabletAction, useTabletStatus } from '@/lib/data/queries/tablet'
  import { bytes, orderLabel, remaining, routes, saveLabel, syncedAt, tabletJobs, unlinkedTitles } from '@/lib/tablet'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { navigateToTab } from '@/router/navigation'
  import { launchHold, showTablet } from '@/store/tablet'
  import { buildPath } from '@/store/tabs/schema'

  const status = useTabletStatus()
  const action = useTabletAction()
  const pc = $derived($status.data)
  const report = $derived(pc?.report)
  const jobs = $derived(tabletJobs(pc))
  const unlinked = $derived(unlinkedTitles(pc))
  const installedCount = $derived((pc?.onDevice?.length ?? 0) + unlinked.length)
  const active = $derived(jobs.find(item => item.job?.state === 'receiving')?.job)
  const route = $derived(pc?.online && report ? routes[report.route] ?? '接続中' : '未接続')
  const summary = $derived(pc?.paired ? `タブレット · ${route}` : 'タブレットを追加')
  let code = $state('')
  let expiry = $state(0)
  let now = $state(Date.now())
  let revoke = $state(false)
  let opening = $state(false)
  let lastRevision = ''
  let restarted = false
  let offered = false
  const seconds = $derived(Math.max(0, Math.ceil((expiry - now) / 1000)))

  function pair() {
    offered = true
    opening = true
    $action.mutate({ op: 'pair' }, {
      onSuccess: (reply) => {
        if (!$showTablet) {
          $action.mutate({ op: 'cancelPair' })
          return
        }
        now = Date.now()
        code = reply.image ?? ''
        expiry = reply.expires ?? 0
      },
      onSettled: () => { opening = false },
    })
  }

  function close() {
    if (code && !pc?.paired)
      $action.mutate({ op: 'cancelPair' })
    showTablet.set(false)
    offered = false
    revoke = false
    code = ''
  }

  function send(id: string, value: TabletOrder) {
    $action.mutate({ op: 'order', id, action: value })
  }

  function openGame(game: TabletGame) {
    const route = ROUTE_REGISTRY.find(descriptor => descriptor.kind === 'works')!
    close()
    navigateToTab(`${buildPath(route, game.workId)}?${new URLSearchParams({ gamename: game.title })}`)
  }

  function onKey(event: KeyboardEvent) {
    if (event.key !== 'Escape' || (!$showTablet && !$launchHold))
      return
    event.preventDefault()
    if ($launchHold)
      $launchHold.resolve('cancel')
    else
      close()
  }

  $effect(() => {
    if ($showTablet) {
      void untrack(() => $status.refetch())
      const timer = setInterval(() => {
        now = Date.now()
      }, 1000)
      return () => clearInterval(timer)
    }
  })

  $effect(() => {
    if (pc?.revision) {
      const revision = `${pc.revision}.${pc.historyRevision ?? 0}`
      if (lastRevision && lastRevision !== revision)
        untrack(refreshTabletEdits)
      lastRevision = revision
    }
    if (pc?.installed && !pc.ok && pc.paired && !restarted) {
      restarted = true
      untrack(() => $action.mutate({ op: 'start' }))
    }
    if (pc?.paired) {
      code = ''
    }
    else if ($showTablet && pc?.ok && !offered) {
      untrack(pair)
    }
  })
</script>

<svelte:window onkeydown={onKey} />

<button class='tool' class:transferring={jobs.length > 0} title={summary} aria-label={summary} onclick={() => showTablet.set(true)}>
  <span class='i-material-symbols-tablet-android-outline-rounded h-5 w-5' aria-hidden='true'></span>
  {#if active?.total}
    <span>{Math.floor(active.received * 100 / active.total)}%</span>
  {:else if jobs.length}
    <span>{jobs.length}</span>
  {:else if pc?.online}
    <span class='dot'></span>
  {/if}
</button>

<Modal isOpen={$showTablet} title={pc?.paired ? 'タブレット' : 'タブレットを追加'} maxWidth='max-w-120' withFooter={false} onclose={close}>
  <div class='pane'>
    {#if !pc}
      <p>PC の連携サービスを確認しています…</p>
    {:else if !pc.ok}
      <h3>{pc.installed ? '連携サービスが停止しています' : 'PC 版 Ergroid の準備'}</h3>
      {#if pc.installed}
        <Button text='連携サービスを開始' disabled={$action.isPending} onclick={() => $action.mutate({ op: 'start' })} />
      {:else}
        <p>PC 版 Ergroid のセットアップを実行してください。セットアップ後、ここでタブレットを追加できます。</p>
        <Button text='もう一度確認' onclick={() => $status.refetch()} />
      {/if}
    {:else if !pc.paired}
      <h3>Ergroid で QR コードを読み取る</h3>
      <p>同じ Wi-Fi か許可済みの USB で接続し、Ergroid の「PC と連携」を開いてください。</p>
      {#if code && seconds > 0}
        <div class='qr'>
          <img width='240' height='240' src={`data:image/png;base64,${code}`} alt='この PC と連携するための QR コード' />
          <p>あと {seconds} 秒有効 · 他の人には見せないでください</p>
        </div>
      {:else}
        <Button text={opening ? '準備中…' : 'QR コードを表示'} disabled={opening || $action.isPending} onclick={pair} />
      {/if}
      <p>登録は初回だけです。セーブの共有には両方の端末で同じ Google アカウントを使います。</p>
      {#if !pc.drive}
        <Button text='PC で Google Drive に接続' onclick={() => $action.mutate({ op: 'openSettings' })} />
      {/if}
    {:else}
      <section class='device'>
        <div class='device-icon'><span class='i-material-symbols-tablet-android-outline-rounded h-7 w-7'></span></div>
        <div class='grow'>
          <h3>{pc.device || 'Ergroid'}</h3>
          <p class:online={pc.online}>{route}{!pc.online && pc.seen ? ` · 最終接続 ${syncedAt(pc.seen)}` : ''}</p>
        </div>
        {#if report}
          <div class='capacity'>空き {bytes(report.free)}</div>
        {/if}
      </section>
      {#if !pc.online}
        <p>Ergroid を開くと予約した作品を受け取れます。一度 USB で連携した端末は、ケーブルをつなぐだけで自動で受け取れます。</p>
      {/if}
      <section>
        <div class='line'>
          <h3>転送{jobs.length ? ` · ${jobs.length}` : ''}</h3>
          <span class='note'>PC から取得可能 {pc.count ?? 0} 件</span>
        </div>
        {#each jobs as row (row.id)}
          {@const job = row.job}
          {@const locked = job?.state === 'installing' || job?.state === 'verifying'}
          <div class='job'>
            <strong>{row.title}</strong>
            {#if job?.total}
              <progress max={job.total} value={job.received}></progress>
              <p>{bytes(job.received)} / {bytes(job.total)}{pc.online && job.speed > 0 ? ` · ${bytes(job.speed)}/秒 · ${remaining(job)}` : ''}</p>
            {/if}
            <div class='line'>
              <p class:warning={job?.state === 'failed'}>{row.order ? orderLabel(row.order) : job?.message}</p>
              {#if !locked && row.order !== 'cancel'}
                <div class='controls'>
                  {#if job && !row.order}
                    {#if job.state === 'paused' || job.state === 'failed'}
                      <button onclick={() => send(row.id, 'resume')}>{job.state === 'failed' ? '再試行' : '再開'}</button>
                    {:else}
                      <button onclick={() => send(row.id, 'pause')}>一時停止</button>
                    {/if}
                  {/if}
                  <button onclick={() => send(row.id, 'cancel')}>取り消す</button>
                </div>
              {/if}
            </div>
          </div>
        {:else}
          <p>作品ページの「タブレットに入れる」から転送できます。Ergroid の一覧からも直接選べます。</p>
        {/each}
      </section>
      {#if installedCount}
        <details>
          <summary>タブレットにある作品 · {installedCount}</summary>
          <div class='installed'>
            {#each pc.onDevice ?? [] as game (game.id)}
              {@const label = saveLabel(pc, game)}
              <button title={game.title} onclick={() => openGame(game)}>
                <span>{game.title}</span>
                <span class='note' class:warning={label.warning}>{label.text}</span>
              </button>
            {/each}
            {#each unlinked as game, index (index)}
              <div class='local' title={game.title}>
                <span>{game.title}</span>
                <span class='note'>PC 未連携</span>
              </div>
            {/each}
          </div>
        </details>
      {/if}
      <section>
        <div class='line'>
          <h3>セーブの共有</h3>
          <button onclick={() => $action.mutate({ op: 'openSettings' })}>{pc.drive ? '同期の設定' : 'Google Drive に接続'}</button>
        </div>
        {#if !pc.drive}
          <p class='warning'>PC とタブレットの両方で同じ Google アカウントに接続してください。</p>
        {:else if report?.autoSync === false}
          <p class='warning'>Ergroid の接続表示から「セーブの同期設定を開く」を押し、自動同期を有効にしてください。</p>
        {:else if report?.conflicts?.length}
          <p class='warning'>セーブが競合しています。Ergroid で作品の「セーブデータ同期」を開いてください。</p>
        {:else if report?.pending?.length}
          <p class='warning'>タブレットから {report.pending.length} 件のセーブの送信を待っています。</p>
        {:else}
          <p>{report?.autoSync ? '両端末で自動同期が有効です。' : 'PC の Google Drive は接続済みです。'}ゲームをセーブして終了すると、次に開く端末で引き継げます。</p>
        {/if}
      </section>
      <section>
        <div class='line'>
          <h3>外出先からの接続</h3>
          <span class:online={pc.cloud === 'online'} class='note'>{pc.cloud === 'online' ? '待機中' : pc.cloud === 'local' ? '自宅のみ' : '接続待ち'}</span>
        </div>
        <p>この PC にログインしたままスリープさせずにおいてください。出発前に Ergroid の接続表示から「外出用の接続テスト」を実行できます。</p>
      </section>
      {#if revoke}
        <section>
          <h3>このタブレットとの連携を解除しますか？</h3>
          <p>予約と転送を中止します。端末に保存済みのゲームとセーブは残ります。</p>
          <div class='line'>
            <Button text='戻る' onclick={() => { revoke = false }} />
            <button class='danger' onclick={() => $action.mutate({ op: 'revoke' }, { onSuccess: close })}>連携を解除する</button>
          </div>
        </section>
      {:else}
        <div class='line'>
          <button disabled={$action.isPending} onclick={() => $action.mutate({ op: 'refresh' })}>ライブラリを更新</button>
          <button class='muted' onclick={() => { revoke = true }}>連携を解除</button>
        </div>
      {/if}
    {/if}
    {#if pc?.error}
      <p class='warning'>{pc.error}</p>
    {/if}
  </div>
</Modal>

{#if $launchHold}
  {@const hold = $launchHold.hold}
  <Modal isOpen title='セーブの引き継ぎ' maxWidth='max-w-110' withFooter={false} onclose={() => $launchHold?.resolve('cancel')}>
    <div class='pane'>
      <h3>{hold.message || 'セーブの同期が完了していません。'}</h3>
      {#if hold.synced}
        <p>最終同期 {syncedAt(hold.synced)}</p>
      {/if}
      {#if hold.canOffline}
        <p>手元のセーブで遊ぶと、後から両方の端末の変更が見つかることがあります。</p>
      {/if}
      <div class='line'>
        <button class='muted' onclick={() => $launchHold?.resolve('cancel')}>キャンセル</button>
        {#if hold.canOffline}
          <button onclick={() => $launchHold?.resolve('offline')}>この PC のセーブで遊ぶ</button>
        {/if}
        {#if hold.conflict}
          <button onclick={() => $action.mutate({ op: 'openSettings' })}>競合を確認</button>
        {/if}
        <Button variant='success' text='再確認' onclick={() => $launchHold?.resolve('retry')} />
      </div>
    </div>
  </Modal>
{/if}

<style>
  button { border: 0; background: none; color: #a7d9fe; font-size: 0.8125rem; padding: 0.25rem 0; }
  button:hover { text-decoration: underline; }
  .tool {
    position: relative; display: inline-flex; align-items: center; justify-content: center; gap: 0.25rem;
    height: 100%; min-width: 2.5rem; padding: 0 0.45rem; font-size: 0.75rem; color: #cdd9e5;
  }
  .tool:hover { background: #ffffff16; text-decoration: none; }
  .tool.transferring { color: #a7d9fe; font-variant-numeric: tabular-nums; }
  .dot { position: absolute; bottom: 4px; right: 7px; height: 7px; width: 7px; border-radius: 50%; background: #68d9ae; box-shadow: 0 0 0 2px #202020; }
  .pane { display: grid; gap: 1rem; line-height: 1.55; font-size: 0.875rem; }
  h3 { font-weight: 600; font-size: 0.9375rem; margin: 0; }
  p, .note { color: #a5b3c0; margin: 0; font-size: 0.8125rem; }
  .device, .line, .controls { display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; }
  .device { padding: 0.875rem; background: #20262d; border-radius: 10px; }
  .device-icon { display: grid; place-items: center; color: #a7d9fe; }
  .capacity { color: #cdd9e5; font-size: 0.8125rem; font-variant-numeric: tabular-nums; }
  .controls { flex-shrink: 0; }
  .line { flex-wrap: wrap; row-gap: 0.25rem; }
  .qr { display: grid; justify-items: center; gap: 0.5rem; }
  .qr img { border-radius: 8px; image-rendering: pixelated; }
  .muted { color: #a5b3c0; }
  .online { color: #68d9ae; }
  .danger { color: #ffaaa4; }
  .warning { color: #f8cb75; }
  section:not(.device) { display: grid; gap: 0.4rem; border-bottom: 1px solid #414a54; padding-bottom: 0.875rem; }
  .job { display: grid; gap: 0.25rem; padding-top: 0.5rem; font-variant-numeric: tabular-nums; }
  .job strong { overflow-wrap: anywhere; }
  summary { cursor: pointer; color: #cdd9e5; font-size: 0.875rem; font-weight: 500; }
  .installed { display: grid; gap: 0.25rem; margin-top: 0.5rem; max-height: 12rem; overflow-y: auto; }
  .installed button, .installed .local {
    display: grid; gap: 0.25rem; min-width: 0; text-align: left; padding: 0.5rem 0.625rem;
    background: #20262d; border-radius: 6px;
  }
  .installed button:hover { background: #303943; text-decoration: none; }
  .installed span { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  progress { width: 100%; height: 0.375rem; border: none; appearance: none; }
  progress::-webkit-progress-bar { border-radius: 1rem; background: #444e59; }
  progress::-webkit-progress-value { border-radius: 1rem; background: #80cafa; }
</style>
