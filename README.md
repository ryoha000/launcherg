# Launcherg

## How to use

https://youtu.be/SZnOkYNIeG0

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
