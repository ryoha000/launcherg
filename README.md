# Launcherg

## How to use

https://youtu.be/SZnOkYNIeG0

### タブレット連携が停止したとき

Launcherg の起動中は、ペアリング済みの PC 版 Ergroid の連携サービスをバックグラウンドで監視します。サービスが終了すると、手動で終了した場合も含めて自動で起動し直します。連続して停止した場合は再試行の間隔を 5 秒から最大 60 秒まで延ばし、1 分以上の稼働を確認すると元に戻します。タブレットがオフラインでも、稼働中のサービスは再起動しません。

停止の原因を調べるには、次のローカルログを同じプロセス ID（`pid`）で照合します。Launcherg の時刻は UTC、Ergroid の時刻は PC の現地時間です。

- `%LOCALAPPDATA%\ryoha.moe\logs\tablet-watchdog.log` に、Launcherg の起動・終了（`launcher_pid`）、監視対象（`pid`）、検出した終了コード、再起動の試行と結果が残ります。同じ内容は通常ログ `Launcherg.log` の `tablet:` 行でも確認できます。
- Launcherg は起動時に各ログのサイズを個別に確認します。256 KiB を超えたファイルは日時付きで退避し、それぞれ現行分と過去 4 ファイルを残します。直前の記録が見当たらない場合は同じフォルダーの `tablet-watchdog_*.log` も確認してください。更新前の監視記録は `Launcherg_*.log` にも残ります。
- 診断ログ対応版の PC 版 Ergroid は `%LOCALAPPDATA%\Ergroid\link\agent.log` に、起動、終了要求の経路、正常終了、未処理例外の種類と呼び出し履歴を記録します。直前のログは `agent.log.old` です。

サービス自身がログを書けないときは、Launcherg 側の終了コードと同時刻の Windows イベントログを確認してください。Launcherg も同時に強制終了した場合や監視していない間の停止は、終了コードが残らないことがあります。終了コードだけでは終了させたアプリを特定できないことがあります。

## Development

```bash
go run github.com/go-task/task/v3/cmd/task@latest init
```

開発版は、インストール済みのLaunchergを閉じてから起動します。

```bash
task dev
```

画面（Svelte / CSS）の変更は保存すると自動で反映されます。Rustの変更時は再ビルドして再起動します。MSIの作成・インストールは不要です。終了するときはターミナルで `Ctrl+C` を押してください。

開発版も通常版と同じライブラリ・設定を使用します。ブラウザ拡張やNative Hostを変更した場合は `task build:extension` と `node scripts/stage-release-resources.mjs` を実行して開発版を再起動し、アプリのブラウザ連携手順から準備し直して拡張機能を再読み込みしてください。

大規模なライブラリでの表示や同期を検証するには、[性能の計測手順と結果](docs/performance.md) を参照してください。

### 手元の変更をこのPCにインストールする（Windows x64）

開発環境をセットアップしたら、リポジトリのルートで次を実行し、Windows の管理者権限の確認を許可してください。

```powershell
task install:local
```

未コミットの変更を含め、本体・ブラウザ拡張・Native Host をまとめてビルドし、同じバージョンでも上書きインストールします。コミットやバージョン変更は不要です。通常版が起動中ならビルド成功後に閉じ、更新後に開き直します。ブラウザ拡張を変更した場合は、Launcherg の起動後にブラウザの拡張機能管理画面で再読み込みしてください。

`task install:local -- -WhatIf` で、アプリを閉じずにビルドとインストール対象の確認まで実行できます。インストール時のログは `release-artifacts/install-local.log` に出力されます。

## privacy policy

### Japanese

Launcherg はユーザーやユーザーに関係する情報の収集をしません。\
Launcherg はユーザーのキー入力の収集をしません。\
Launcherg は自身で開いたファイルの情報を収集しません。

### English

Launcherg do not collect any personal information or privacy-related information about user.\
Launcherg do not collect information of keyboard typing by user.\
Launcherg do not collect the information of files opened by Launcherg.
