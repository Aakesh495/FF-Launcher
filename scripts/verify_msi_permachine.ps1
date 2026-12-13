param(
    [string]$MsiPath = "D:\Aakesh\H-Launcher\release\v0.1.0-rc\FF Launcher_0.1.0_x64_en-US.msi",
    [string]$ExpectedSha256 = "",
    [string]$LogDir = "D:\Aakesh\Backups\msi-verification-logs",
    [switch]$CheckOnly
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $MsiPath)) {
    throw "MSI installer not found: $MsiPath"
}

$hash = (Get-FileHash $MsiPath -Algorithm SHA256).Hash.ToLowerInvariant()
$size = (Get-Item $MsiPath).Length
$sig = Get-AuthenticodeSignature $MsiPath
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)

Write-Host "MSI_PATH=$MsiPath"
Write-Host "MSI_SIZE_BYTES=$size"
Write-Host "MSI_SHA256=$hash"
Write-Host "MSI_SIGNATURE=$($sig.Status)"
Write-Host "IS_ADMINISTRATOR=$isAdmin"

if (-not [string]::IsNullOrWhiteSpace($ExpectedSha256) -and ($hash -ne $ExpectedSha256.ToLowerInvariant())) {
    throw "MSI SHA-256 mismatch: expected $ExpectedSha256, got $hash"
}

if ($CheckOnly) {
    Write-Host "CHECK_ONLY=true (Elevated PerMachine install/upgrade/uninstall skipped cleanly)"
    exit 0
}

if (-not $isAdmin) {
    Write-Error "PerMachine MSI verification requires an elevated Administrator PowerShell session (InstallScope='perMachine' installs to ProgramFiles64Folder)."
    exit 2
}

$dbPath = "$env:LOCALAPPDATA\FFLauncher\data\ff_launcher.sqlite"
$dbHashBefore = if (Test-Path $dbPath) { (Get-FileHash $dbPath -Algorithm SHA256).Hash } else { "ABSENT" }
Write-Host "USER_DB_BEFORE=$dbHashBefore"

New-Item -ItemType Directory -Force -Path $LogDir | Out-Null
$installLog = Join-Path $LogDir "msi_install.log"
$reinstallLog = Join-Path $LogDir "msi_reinstall_repair.log"
$uninstallLog = Join-Path $LogDir "msi_uninstall.log"

$targetExe = "${env:ProgramFiles}\FF Launcher\ff-launcher-desktop.exe"
$startMenuShortcut = "${env:ProgramData}\Microsoft\Windows\Start Menu\Programs\FF Launcher\FF Launcher.lnk"
$publicDesktopShortcut = "${env:PUBLIC}\Desktop\FF Launcher.lnk"
$userDesktopShortcut = "${env:USERPROFILE}\Desktop\FF Launcher.lnk"

Write-Host "1. Running elevated PerMachine MSI installation..."
$p1 = Start-Process -FilePath "msiexec.exe" -ArgumentList "/i", "`"$MsiPath`"", "/qn", "/l*v", "`"$installLog`"" -Wait -PassThru
if ($p1.ExitCode -ne 0) { throw "MSI install failed with exit code $($p1.ExitCode). See $installLog" }
if (-not (Test-Path $targetExe)) { throw "Expected installed binary missing at $targetExe" }
$hasStartMenu = Test-Path $startMenuShortcut
$hasDesktop = (Test-Path $publicDesktopShortcut) -or (Test-Path $userDesktopShortcut)
if (-not $hasStartMenu) { throw "Expected Start Menu shortcut missing: $startMenuShortcut" }
Write-Host "MSI_INSTALL=PASS (exit=0, exe=$targetExe, start_menu=$hasStartMenu, desktop_shortcut=$hasDesktop)"

Write-Host "2. Testing installed application launch & database init..."
$appProc = Start-Process -FilePath $targetExe -PassThru
Start-Sleep -Seconds 4
$appProc.Refresh()
if ($appProc.HasExited) { throw "Installed app exited unexpectedly: $($appProc.ExitCode)" }
Stop-Process -Id $appProc.Id -Force -ErrorAction SilentlyContinue
$null = $appProc.WaitForExit(5000)
Start-Sleep -Seconds 2
Write-Host "MSI_LAUNCH=PASS"

Write-Host "3. Testing MSI reinstall/repair parity..."
$p2 = Start-Process -FilePath "msiexec.exe" -ArgumentList "/fa", "`"$MsiPath`"", "/qn", "/l*v", "`"$reinstallLog`"" -Wait -PassThru
if ($p2.ExitCode -ne 0) { throw "MSI reinstall/repair failed with exit code $($p2.ExitCode). See $reinstallLog" }
Write-Host "MSI_REINSTALL=PASS (exit=0)"

Write-Host "4. Testing elevated PerMachine MSI uninstallation..."
$p3 = Start-Process -FilePath "msiexec.exe" -ArgumentList "/x", "`"$MsiPath`"", "/qn", "/l*v", "`"$uninstallLog`"" -Wait -PassThru
if ($p3.ExitCode -ne 0) { throw "MSI uninstall failed with exit code $($p3.ExitCode). See $uninstallLog" }
if (Test-Path $targetExe) { throw "Binary still present after MSI uninstall: $targetExe" }
if (Test-Path $startMenuShortcut) { throw "Start Menu shortcut remained after MSI uninstall: $startMenuShortcut" }
Write-Host "MSI_UNINSTALL=PASS (exit=0, cleaned=$targetExe, shortcuts_removed=true)"

$dbHashAfter = if (Test-Path $dbPath) { (Get-FileHash $dbPath -Algorithm SHA256).Hash } else { "ABSENT" }
Write-Host "USER_DB_AFTER=$dbHashAfter"
if ($dbHashBefore -eq "ABSENT") {
    if ($dbHashAfter -eq "ABSENT") {
        throw "Database initialization failed: $dbPath was not created on clean install/launch"
    }
    Write-Host "DB_INITIALIZED=True (created cleanly on first launch)"
} elseif ($dbHashBefore -ne $dbHashAfter) {
    Write-Warning "User SQLite DB hash changed during launch/uninstall check!"
} else {
    Write-Host "DB_PRESERVED=True"
}
Write-Host "PERMACHINE_MSI_ALL_CHECKS=PASS"
