param(
    [string]$ExePath = "D:\Aakesh\H-Launcher\target\release\ff-launcher-desktop.exe",
    [string]$ReportPath = ""
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $ExePath)) {
    throw "Release binary not found at: $ExePath"
}

Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
Add-Type -TypeDefinition '
using System;
using System.Text;
using System.Runtime.InteropServices;
public class FfUiaAuditWin {
  public delegate bool EnumProc(IntPtr hwnd, IntPtr lp);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr lp);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr hwnd, StringBuilder sb, int n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr hwnd, int x, int y, int w, int h, bool repaint);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out RECT r);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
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

Stop-Process -Name "ff-launcher-desktop" -Force -ErrorAction SilentlyContinue
$proc = Start-Process -FilePath $ExePath -PassThru
$null = $proc.Handle
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$hwnd = [IntPtr]::Zero
while ($hwnd -eq [IntPtr]::Zero -and -not $proc.HasExited -and $sw.ElapsedMilliseconds -lt 15000) {
    Start-Sleep -Milliseconds 100
    $hwnd = [FfUiaAuditWin]::FindVisible([uint32]$proc.Id, "FF Launcher")
}
if ($hwnd -eq [IntPtr]::Zero) {
    if (-not $proc.HasExited) { $proc.Kill() }
    throw "FF Launcher window did not appear"
}
$root = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
$btnCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
$readyDeadline = (Get-Date).AddSeconds(10)
while ((Get-Date) -lt $readyDeadline) {
    $btnsBoot = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $btnCond)
    if ($btnsBoot | Where-Object { $_.Current.Name -like "Dashboard*" } | Select-Object -First 1) {
        break
    }
    Start-Sleep -Milliseconds 250
}
Start-Sleep -Milliseconds 350
$editCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Edit)
$comboCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::ComboBox)
$chkCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::CheckBox)
$sliderCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Slider)

$failures = 0
$lines = New-Object System.Collections.Generic.List[string]

function Audit-CurrentView([string]$label) {
    $rect = New-Object FfUiaAuditWin+RECT
    [void][FfUiaAuditWin]::GetWindowRect($hwnd, [ref]$rect)
    $all = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    $btns = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $btnCond)
    $edits = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $editCond)
    $combos = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $comboCond)
    $chks = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $chkCond)
    $sliders = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $sliderCond)

    $uBtn = @($btns | Where-Object { [string]::IsNullOrWhiteSpace($_.Current.Name) }).Count
    $uEdit = @($edits | Where-Object { [string]::IsNullOrWhiteSpace($_.Current.Name) }).Count
    $uCombo = @($combos | Where-Object { [string]::IsNullOrWhiteSpace($_.Current.Name) }).Count
    $uChk = @($chks | Where-Object { [string]::IsNullOrWhiteSpace($_.Current.Name) }).Count
    $uSlider = @($sliders | Where-Object { [string]::IsNullOrWhiteSpace($_.Current.Name) }).Count

    $clipped = 0
    foreach ($b in $btns) {
        $br = $b.Current.BoundingRectangle
        if (-not $br.IsEmpty -and $br.Width -gt 0 -and $br.Right -gt ($rect.Right + 2)) {
            $clipped++
            $lines.Add("CLIPPED_BUTTON [$label]: '$($b.Current.Name)' right=$($br.Right) winRight=$($rect.Right)")
        }
    }
    $script:failures += ($uBtn + $uEdit + $uCombo + $uChk + $uSlider + $clipped)
    $summary = "VIEW=$label nodes=$($all.Count) btns=$($btns.Count)(unnamed=$uBtn,clip=$clipped) edits=$($edits.Count)(unnamed=$uEdit) combos=$($combos.Count)(unnamed=$uCombo) chks=$($chks.Count)(unnamed=$uChk) sliders=$($sliders.Count)(unnamed=$uSlider)"
    $lines.Add($summary)
    Write-Host $summary
}

try {
$navViews = @("Dashboard", "FF Store", "My Games", "Downloads", "Controls", "FF Runtime", "Performance", "Settings", "Account")
foreach ($v in $navViews) {
    $btnsNow = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $btnCond)
    $target = $btnsNow | Where-Object { $_.Current.Name -like "$v*" } | Select-Object -First 1
    if ($null -eq $target) {
        $script:failures++
        Write-Host "VIEW=$v NAV_MISSING"
        continue
    }
    $target.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Milliseconds 850
    Audit-CurrentView $v
}

# Switch to Tauri minimum window geometry (1024x680 per tauri.conf.json) across ALL 9 views
[void][FfUiaAuditWin]::MoveWindow($hwnd, 40, 40, 1024, 680, $true)
foreach ($narrowView in $navViews) {
    $btnsNow = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $btnCond)
    $target = $btnsNow | Where-Object { $_.Current.Name -like "$narrowView*" } | Select-Object -First 1
    if ($target) {
        $target.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
        Start-Sleep -Milliseconds 650
        Audit-CurrentView "$narrowView@1024x680"
    } else {
        $script:failures++
        $lines.Add("NARROW_NAV_MISSING [$narrowView@1024x680]")
        Write-Host "VIEW=$narrowView@1024x680 NAV_MISSING"
    }
}
} finally {
    [FfUiaAuditWin]::Close($hwnd)
    $proc.WaitForExit(5000) | Out-Null
    if (-not $proc.HasExited) { $proc.Kill() }
}

if (-not [string]::IsNullOrWhiteSpace($ReportPath)) {
    $parent = Split-Path -Parent $ReportPath
    if ($parent) { New-Item -ItemType Directory -Force -Path $parent | Out-Null }
    $lines | Set-Content -Path $ReportPath -Encoding UTF8
}

Write-Host "UIA_AUDIT_TOTAL_FAILURES=$failures"
if ($failures -gt 0) { exit 1 }
