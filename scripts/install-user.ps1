# Update only the current user's copy. Keep the machine-wide MSI available for rollback.
[CmdletBinding()]
param([switch]$UseExistingBuild, [switch]$Open)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if (!$UseExistingBuild) {
    $null | task --dir $root build:release
    if ($LASTEXITCODE) { throw 'ビルドに失敗しました。' }
}
$source = Join-Path $root 'src-tauri/target/release'
$homeDir = Join-Path $env:LOCALAPPDATA 'Programs/Launcherg'
$backup = Join-Path $env:LOCALAPPDATA 'Launcherg/previous-shortcuts'
$files = 'launcherg.exe', 'extract-icon.exe', 'icons/32x32.png', 'integrations/native-messaging-host.exe'
foreach ($relative in $files) {
    if (!(Test-Path -LiteralPath (Join-Path $source $relative) -PathType Leaf)) { throw "リリースに $relative がありません。" }
}
if (!(Test-Path -LiteralPath (Join-Path $source 'integrations/browser-extension'))) { throw '拡張機能がありません。' }
$exe = Join-Path $homeDir 'launcherg.exe'
$systemExe = Join-Path $env:ProgramFiles 'Launcherg/launcherg.exe'
$running = Get-Process -Name launcherg -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -eq $exe -and $_.MainWindowHandle }
foreach ($process in $running) {
    if (!$process.CloseMainWindow() -or !$process.WaitForExit(15000)) { throw 'Launcherg を終了できません。' }
}
$null = New-Item -ItemType Directory -Force -Path $homeDir, $backup
foreach ($item in 'launcherg.exe', 'extract-icon.exe', 'icons', 'integrations') {
    Copy-Item -LiteralPath (Join-Path $source $item) -Destination $homeDir -Recurse -Force
}
foreach ($relative in $files) {
    $original = (Get-FileHash -LiteralPath (Join-Path $source $relative)).Hash
    if ($original -ne (Get-FileHash -LiteralPath (Join-Path $homeDir $relative)).Hash) { throw "コピーを確認できません。 $relative" }
}

$shell = New-Object -ComObject WScript.Shell
function Set-UserLaunchergShortcut([string]$Path, [string]$Kind, [bool]$ExistingOnly) {
    if ($ExistingOnly -and !(Test-Path -LiteralPath $Path)) { return }
    $null = New-Item -ItemType Directory -Path (Split-Path -Parent $Path) -Force
    $lnk = $shell.CreateShortcut($Path)
    if (Test-Path -LiteralPath $Path) {
        if ($lnk.TargetPath -eq $exe) { return }
        if ($lnk.TargetPath -ne $systemExe -or $lnk.Arguments) { return }
        $previous = Join-Path $backup "$Kind.lnk"
        if (!(Test-Path -LiteralPath $previous)) { Copy-Item -LiteralPath $Path -Destination $previous }
    }
    $lnk.TargetPath = $exe
    $lnk.WorkingDirectory = $homeDir
    $lnk.IconLocation = "$exe,0"
    $lnk.Description = 'Launcherg'
    $lnk.Save()
    if ($shell.CreateShortcut($Path).TargetPath -ne $exe) { throw "ショートカットを設定できません。 $Path" }
    Write-Host "更新しました $Path"
}
Set-UserLaunchergShortcut (Join-Path ([Environment]::GetFolderPath('Programs')) 'Launcherg/Launcherg.lnk') 'start' $false
Set-UserLaunchergShortcut (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Launcherg（タブレット連携）.lnk') 'desktop' $false
Set-UserLaunchergShortcut (Join-Path $env:APPDATA 'Microsoft/Internet Explorer/Quick Launch/User Pinned/TaskBar/Launcherg.lnk') 'taskbar' $true
if ($Open -or $running) { Start-Process -FilePath $exe -WorkingDirectory $homeDir -WindowStyle Normal }
Write-Host "インストール先 $exe"
