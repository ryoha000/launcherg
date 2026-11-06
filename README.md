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

## privacy policy

### Japanese

Launcherg はユーザーやユーザーに関係する情報の収集をしません。\
Launcherg はユーザーのキー入力の収集をしません。\
Launcherg は自身で開いたファイルの情報を収集しません。

### English

Launcherg do not collect any personal information or privacy-related information about user.\
Launcherg do not collect information of keyboard typing by user.\
Launcherg do not collect the information of files opened by Launcherg.
