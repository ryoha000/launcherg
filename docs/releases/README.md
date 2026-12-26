# Windows 版の自動更新

1. バージョンを揃え、`docs/releases/x.y.z.md` を用意します。見出しの次の段落は更新ダイアログにそのまま出るため、短い日本語のプレーンテキストにします。0.3.3 の見出しと質問は英語で固定です。
2. `node scripts/check-release-version.mjs` と `node --test scripts/tests/updater.test.mjs` を実行します。署名付きビルドは GitHub Actions の「Release candidate」で確認できます。手動実行と `release/**` ブランチでは成果物だけを作ります。
3. 配信ワークフローを含む変更を main に反映し、バージョンと同じタグ（例 `0.4.3`）を push します。CI が署名付き ZIP を検証し、GitHub Release の下書きを作ります。
4. 配信するときは下書きの「Set as a pre-release」を外して正式公開します。プレリリースを公開しただけでは既存ユーザーへの配信は始まりません。
5. 「Publish Windows update」の成功と [公開中の更新情報](https://raw.githubusercontent.com/ryoha000/launcherg/main/.tauri-updater.json) を確認します。公開 URL で取得した ZIP の署名とファイル名を照合してから、ワークフローが main の更新情報を変更します。取得や push が失敗した場合は、原因を解消して該当の実行を再実行します。同じ版や古い版には戻りません。

旧 `update.ps1` は Tauri 1 用です。現在の配信には使用しません。0.3.3 から更新できるよう、既存の公開鍵と更新先 URL、`v1Compatible` の ZIP 形式を維持してください。
