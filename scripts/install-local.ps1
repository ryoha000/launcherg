[CmdletBinding(SupportsShouldProcess)]
param()

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$config = Get-Content -Raw -LiteralPath "$root/src-tauri/tauri.conf.json" | ConvertFrom-Json
$name = "$($config.productName)_$($config.version)_x64_$($config.bundle.windows.wix.language).msi"
$started = [DateTime]::UtcNow
# ビルド中に Vite+ などの初回設定で入力待ちにならないよう、標準入力を閉じる。
$null | task --dir $root build:release
if ($LASTEXITCODE -ne 0) {
    throw 'ビルドに失敗したため、インストールを中止しました。'
}

# 同じバージョンの古い MSI が残っていても、今回生成したものだけを使う。
$msi = Get-Item -LiteralPath "$root/src-tauri/target/release/bundle/msi/$name"
if ($msi.LastWriteTimeUtc -lt $started) {
    throw "今回のビルドで $name が更新されていません。"
}

$installDir = Get-ItemPropertyValue -LiteralPath 'HKCU:\Software\moe\Launcherg' -Name InstallDir -ErrorAction SilentlyContinue
$exe = Join-Path ($installDir ?? "$env:ProgramFiles\Launcherg") 'launcherg.exe'
$app = Get-Process -Name launcherg -ErrorAction SilentlyContinue | Where-Object Path -EQ $exe
if (!$PSCmdlet.ShouldProcess($msi.FullName, 'Launcherg のインストール')) {
    return
}

if ($app) {
    Write-Host '起動中の Launcherg を終了しています。'
    if (!$app.CloseMainWindow() -or !$app.WaitForExit(15000)) {
        throw 'Launcherg を終了できませんでした。アプリを閉じてから再実行してください。'
    }
}

$log = Join-Path $root 'release-artifacts/install-local.log'
$restartRequired = $false
try {
    Write-Host "$name をインストールしています。"
    $arguments = '/i "{0}" /quiet /norestart /L*v "{1}"' -f $msi.FullName, $log
    $installer = Start-Process -FilePath "$env:SystemRoot\System32\msiexec.exe" -ArgumentList $arguments `
        -Verb RunAs -WindowStyle Hidden -Wait -PassThru
    switch ($installer.ExitCode) {
        0 { Write-Host "Launcherg $($config.version) をインストールしました。" }
        3010 {
            $restartRequired = $true
            Write-Warning '更新を完了するには Windows を再起動してください。'
        }
        default { throw "インストールに失敗しました（終了コード $($installer.ExitCode)）。ログ: $log" }
    }
}
finally {
    if ($app -and !$restartRequired -and (Test-Path -LiteralPath $exe)) {
        Start-Process -FilePath $exe -WorkingDirectory (Split-Path -Parent $exe)
    }
}
