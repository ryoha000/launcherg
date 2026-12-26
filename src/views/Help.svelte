<script lang='ts'>
  import { route } from '@mateothegreat/svelte5-router'
  import Button from '@/components/UI/Button.svelte'
  import CopyField from '@/components/UI/CopyField.svelte'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { gameAdd, purchaseLibraryUrl, showInstallations } from '@/store/gameAdd'
  import { buildPath } from '@/store/tabs/schema'
</script>
<div class='mx-auto h-full max-w-2xl overflow-y-auto p-8 text-text-primary space-y-8'>
  <h1 class='text-h2 font-semibold'>ヘルプ</h1>
  <section class='space-y-3'>
    <h2 class='text-h3 font-medium'>ゲームを追加する</h2>
    <p class='text-(body2 text-secondary)'>インストール済みのゲームは、フォルダからまとめて追加するか、起動ファイルを選んで追加できます。</p>
    <p class='text-(body2 text-secondary)'>DMM/DLsiteで購入したゲームは、ブラウザからLaunchergに追加できます。初回は画面の案内に従って拡張機能を設定してください。その後、購入したゲームが並ぶページをブラウザで開くと、自動で追加されます。</p>
    <p class='text-(body2 text-secondary)'>追加したゲームを選び、「インストール」からダウンロードできます。</p>
    <details class='text-(body2 text-secondary)'>
      <summary class='cursor-pointer'>ストアを開いてもゲームが追加されないとき</summary>
      <div class='mt-3 space-y-3'>
        <p>ログインを求められたら、ストアにログインしてください。ゲームが複数のページに分かれている場合は、続きのページも開いてください。</p>
        <p>ストアはWindowsで既定に設定したブラウザで開きます。拡張機能を追加したブラウザが異なる場合は、次のURLをコピーしてそのブラウザで開いてください。</p>
        <CopyField value={purchaseLibraryUrl('DMM')} label='DMMで購入したゲームを表示するURL' />
        <CopyField value={purchaseLibraryUrl('DLsite')} label='DLsiteで購入したゲームを表示するURL' />
      </div>
    </details>
    <Button text='ゲームを追加' onclick={() => gameAdd.set({})} />
  </section>
  <section class='space-y-3'>
    <h2 class='text-h3 font-medium'>インストールの確認</h2>
    <p class='text-(body2 text-secondary)'>進み具合は作品画面と右上の件数から確認できます。「ブラウザで確認」と表示されたら、ダウンロードに使ったブラウザで Ctrl + J を押し、対象ファイルの警告を確認してください。</p>
    <p class='text-(body2 text-secondary)'>インストールに失敗したゲームは、ここから再試行できます。「あとで」を選んだゲームは履歴に残ります。</p>
    <Button text='インストール状況と履歴' leftIcon='i-material-symbols-history-rounded' onclick={() => showInstallations.set(true)} />
  </section>
  <details class='border-t border-border-primary pt-5'>
    <summary class='cursor-pointer font-medium'>トラブルシューティング</summary>
    <div class='mt-4 text-(body2 text-secondary) space-y-4'>
      <p>問題が解消しない場合は、連携ログから処理の詳細を確認できます。</p>
      <a use:route href={buildPath(ROUTE_REGISTRY.find(r => r.kind === 'integration-log')!)} class='block text-text-link hover:underline'>ブラウザ連携の詳細ログ</a>
      <a use:route href={buildPath(ROUTE_REGISTRY.find(r => r.kind === 'image-queue')!)} class='block text-text-link hover:underline'>ゲーム画像の取得状況</a>
    </div>
  </details>
</div>
