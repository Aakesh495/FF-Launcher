param(
    [int]$DurationMinutes = 120,
    [int]$MaxCycles = 0,
    [string]$OutDir = "D:\Aakesh\Backups\soak-logs"
)

$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$exePath = Join-Path $root "target\release\ff-launcher-desktop.exe"
$dbPath = "$env:LOCALAPPDATA\FFLauncher\data\ff_launcher.sqlite"
$cargo = "C:\Users\aakes\.rustup\toolchains\stable-x86_64-pc-windows-gnu\bin\cargo.exe"

if (-not (Test-Path (Join-Path $root "Cargo.toml"))) { throw "Missing Cargo.toml under repo root: $root" }
if (-not (Test-Path $exePath)) { throw "Missing release exe: $exePath" }
if (-not (Test-Path $cargo)) { throw "Missing cargo.exe at: $cargo" }

$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "C:\Users\aakes\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained\x86_64-w64-mingw32-gcc.exe"
$env:RUSTC = "C:\Users\aakes\.rustup\toolchains\stable-x86_64-pc-windows-gnu\bin\rustc.exe"
$env:PATH = "C:\Users\aakes\.rustup\toolchains\stable-x86_64-pc-windows-gnu\bin;D:\Aakesh\Tools\w64devkit\bin;" + $env:PATH

Add-Type -TypeDefinition '
using System;
using System.Text;
using System.Runtime.InteropServices;
public class FfSoakWin {
  public delegate bool EnumProc(IntPtr hwnd, IntPtr lp);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr lp);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr hwnd, StringBuilder sb, int n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
  public static IntPtr FindVisible(uint pid, string title) {
    IntPtr res = IntPtr.Zero;
    EnumWindows(delegate(IntPtr h, IntPtr lp) {
      uint p; GetWindowThreadProcessId(h, out p);
      if (p == pid && IsWindowVisible(h)) {
        StringBuilder sb = new StringBuilder(256); GetWindowTextW(h, sb, 256);
        if (sb.ToString() == title) { res = h; return false; }
      }
      return true;
    }, IntPtr.Zero);
    return res;
  }
  public static void Close(IntPtr h) { PostMessageW(h, 0x0010, IntPtr.Zero, IntPtr.Zero); }
}'

$appLogDir = "$env:LOCALAPPDATA\FFLauncher\logs"
$werArchiveDir = "$env:LOCALAPPDATA\Microsoft\Windows\WER\ReportArchive"

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$stamp = Get-Date -Format "yyyyMMdd-HHmmss"
$csvPath = Join-Path $OutDir "soak-$stamp.csv"
$logPath = Join-Path $OutDir "soak-$stamp.log"

"cycle_start,cycle_end,elapsed_sec,cycle,desktop_open_ms,desktop_cpu_sec,desktop_ws_mb,host_cpu_pct,host_free_ram_mb,host_proc_count,disk_d_free_mb,db_sha256,qemu_status,crash_count,app_log_status,status,notes" | Set-Content $csvPath -Encoding UTF8

function Write-SoakLog([string]$msg) {
    $line = "$(Get-Date -Format 'o')  $msg"
    $line | Add-Content $logPath -Encoding UTF8
    Write-Host $line
}

$soakStart = Get-Date
$swTotal = [System.Diagnostics.Stopwatch]::StartNew()
$targetSeconds = $DurationMinutes * 60
$cycle = 0
Write-SoakLog "SOAK_BEGIN start=$($soakStart.ToString('o')) target_minutes=$DurationMinutes max_cycles=$MaxCycles csv=$csvPath"

while ($swTotal.Elapsed.TotalSeconds -lt $targetSeconds) {
    if ($MaxCycles -gt 0 -and $cycle -ge $MaxCycles) { break }
    $cycle++
    $cycleStart = Get-Date
    $crashCount = 0

    # 1. Desktop start/settle/WM_CLOSE cycle
    $swOpen = [System.Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $exePath -PassThru
    $null = $p.Handle
    $hwnd = [IntPtr]::Zero
    while ($hwnd -eq [IntPtr]::Zero -and -not $p.HasExited -and $swOpen.ElapsedMilliseconds -lt 15000) {
        Start-Sleep -Milliseconds 50
        $hwnd = [FfSoakWin]::FindVisible([uint32]$p.Id, "FF Launcher")
    }
    if ($hwnd -eq [IntPtr]::Zero) {
        $crashCount++
        if (-not $p.HasExited) { $p.Kill() }
        Write-SoakLog "SOAK_FAIL cycle=$cycle desktop failed to open window crash_count=$crashCount"
        exit 1
    }
    $openMs = [Math]::Round($swOpen.Elapsed.TotalMilliseconds, 1)
    Start-Sleep -Seconds 2
    $p.Refresh()
    $wsMb = [Math]::Round($p.WorkingSet64 / 1MB, 2)
    $desktopCpuSec = [Math]::Round($p.TotalProcessorTime.TotalSeconds, 2)
    [FfSoakWin]::Close($hwnd)
    $closed = $p.WaitForExit(8000)
    if (-not $closed -or $p.ExitCode -ne 0) {
        $crashCount++
        if (-not $p.HasExited) { $p.Kill() }
        Write-SoakLog "SOAK_FAIL cycle=$cycle desktop failed graceful exit (closed=$closed, exit=$($p.ExitCode))"
        exit 1
    }

    # 2. Periodic WHPX / ADB / Store / APK / Telemetry check (when budget permits >= 90s remaining or cycle 1)
    $notes = "desktop_ok"
    if ($cycle -eq 1 -or ($targetSeconds - $swTotal.Elapsed.TotalSeconds) -ge 90) {
        # Ensure persistent adb daemon runs outside redirected log handles so child wait never stalls.
        $adbExe = Get-Command adb.exe -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source
        if ($adbExe) {
            Start-Process -FilePath $adbExe -ArgumentList @("start-server") -NoNewWindow -Wait | Out-Null
        }

        function Invoke-CargoNoPipeHang([string]$cargoExe, [string[]]$cargoArgs) {
            $psi = [System.Diagnostics.ProcessStartInfo]::new()
            $psi.FileName = $cargoExe
            $psi.Arguments = ($cargoArgs -join " ")
            $psi.WorkingDirectory = $root
            $psi.UseShellExecute = $false
            $proc = [System.Diagnostics.Process]::Start($psi)
            while (-not $proc.HasExited) {
                Start-Sleep -Milliseconds 300
            }
            $proc.WaitForExit()
            return $proc.ExitCode
        }

        $rcCrates = Invoke-CargoNoPipeHang $cargo @("test", "-p", "ff-store", "-p", "ff-downloads", "-p", "ff-apk-manager", "-p", "ff-database", "--offline")
        if ($rcCrates -ne 0) { Write-SoakLog "SOAK_FAIL cycle=$cycle crate tests failed ($rcCrates)"; exit 1 }

        $rcVm = Invoke-CargoNoPipeHang $cargo @("test", "-p", "ff-launcher-desktop", "--test", "phase07_performance_e2e", "--offline", "--", "--ignored", "--nocapture")
        if ($rcVm -ne 0) { Write-SoakLog "SOAK_FAIL cycle=$cycle phase07_performance_e2e failed ($rcVm)"; exit 1 }
        $notes = "desktop+crates+whpx_perf_ok"
    }

    # Poll up to 30s for QEMU/emulator graceful shutdown teardown; capture exact stray identity if slow/leaked
    $stray = $null
    for ($w = 0; $w -lt 60; $w++) {
        $stray = Get-Process -Name "ff-launcher-desktop","qemu-system-x86_64*","emulator*" -ErrorAction SilentlyContinue
        if (-not $stray) { break }
        if ($w -eq 0 -or $w -eq 30) {
            $detail = ($stray | ForEach-Object { "$($_.ProcessName)(pid=$($_.Id))" }) -join ","
            Write-SoakLog "TEARDOWN_WAIT cycle=$cycle t=${w}x0.5s active=$detail"
        }
        Start-Sleep -Milliseconds 500
    }
    $os = Get-CimInstance Win32_OperatingSystem
    $cpuAvg = (Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average
    $hostCpuPct = if ($null -ne $cpuAvg) { [Math]::Round($cpuAvg, 1) } else { -1 }
    $ramFreeMb = [Math]::Round($os.FreePhysicalMemory / 1024, 1)
    $procCount = @(Get-Process -ErrorAction SilentlyContinue).Count
    $diskFreeMb = [Math]::Round((Get-PSDrive D).Free / 1MB, 1)
    $dbSha = if (Test-Path $dbPath) { (Get-FileHash $dbPath -Algorithm SHA256).Hash } else { "ABSENT" }
    $qemuStatus = if ($stray) { "STRAY:" + (($stray | Select-Object -ExpandProperty Name) -join ";") } else { "CLEAN_EXIT" }

    if (Test-Path $werArchiveDir) {
        $recentWer = @(Get-ChildItem $werArchiveDir -Directory -ErrorAction SilentlyContinue | Where-Object { $_.CreationTime -ge $cycleStart -and $_.Name -match "ff-launcher-desktop|qemu|emulator" })
        $crashCount += $recentWer.Count
    }
    $appLogStatus = "ABSENT"
    if (Test-Path $appLogDir) {
        $logFiles = @(Get-ChildItem $appLogDir -File -ErrorAction SilentlyContinue)
        $logBytes = ($logFiles | Measure-Object -Property Length -Sum).Sum
        $appLogStatus = "files=$($logFiles.Count);bytes=$([int64]$logBytes)"
    }
    $cycleEnd = Get-Date
    $rowStatus = if ($qemuStatus -ne "CLEAN_EXIT" -or $crashCount -gt 0) { "FAIL" } else { "PASS" }

    $row = "$($cycleStart.ToString('o')),$($cycleEnd.ToString('o')),$([Math]::Round($swTotal.Elapsed.TotalSeconds,1)),$cycle,$openMs,$desktopCpuSec,$wsMb,$hostCpuPct,$ramFreeMb,$procCount,$diskFreeMb,$dbSha,$qemuStatus,$crashCount,$appLogStatus,$rowStatus,$notes"
    $row | Add-Content $csvPath -Encoding UTF8
    Write-SoakLog "CYCLE_$cycle elapsed=$([Math]::Round($swTotal.Elapsed.TotalSeconds,1))s cpu=${hostCpuPct}% ws=${wsMb}MB procs=$procCount ramFree=${ramFreeMb}MB qemu=$qemuStatus crashes=$crashCount logs=$appLogStatus [$notes]"

    if ($rowStatus -ne "PASS") {
        Write-SoakLog "SOAK_FAIL cycle=$cycle qemu=$qemuStatus crashes=$crashCount"
        exit 1
    }
}

$soakEnd = Get-Date
$swTotal.Stop()
Write-SoakLog "SOAK_COMPLETE start=$($soakStart.ToString('o')) end=$($soakEnd.ToString('o')) cycles=$cycle elapsed_sec=$([Math]::Round($swTotal.Elapsed.TotalSeconds,2)) csv=$csvPath"
