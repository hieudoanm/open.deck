# open-deck-ws — Windows workspace helper invoked by open-deck-server.
# Modes:
#   -Mode list     -> JSON { screens, windows } (global top-left pixel coords)
#   -Mode restore -Plan <file.json> -> JSON restore result
param(
    [Parameter(Mandatory = $true)][string]$Mode,
    [string]$Plan
)

$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Windows.Forms

$src = @'
using System;
using System.Text;
using System.Runtime.InteropServices;
using System.Collections.Generic;
public class ODWin32 {
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hgt, uint flags);
    [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
}
'@
Add-Type -TypeDefinition $src -ReferencedAssemblies System.Windows.Forms

function Get-OdWindows {
    $list = New-Object System.Collections.Generic.List[object]
    $cb = [ODWin32+EnumProc]{
        param($h, $l)
        if (-not [ODWin32]::IsWindowVisible($h)) { return $true }
        $ex = [ODWin32]::GetWindowLong($h, -20)
        if (($ex -band 0x80) -ne 0) { return $true }  # WS_EX_TOOLWINDOW
        $rect = New-Object ODWin32+RECT
        if (-not [ODWin32]::GetWindowRect($h, [ref]$rect)) { return $true }
        $w = $rect.Right - $rect.Left
        $hgt = $rect.Bottom - $rect.Top
        if ($w -le 0 -or $hgt -le 0) { return $true }
        $sb = New-Object System.Text.StringBuilder 512
        [void][ODWin32]::GetWindowText($h, $sb, $sb.Capacity)
        $title = $sb.ToString()
        $procId = 0
        [void][ODWin32]::GetWindowThreadProcessId($h, [ref]$procId)
        if ($procId -eq $PID -or $procId -eq 0) { return $true }
        $app = ''
        try {
            $p = Get-Process -Id $procId -ErrorAction Stop
            $app = $p.Path
            if (-not $app) { $app = $p.ProcessName }
        } catch {
            $app = "pid:$procId"
        }
        $list.Add([pscustomobject]@{
            hwnd  = $h.ToInt64()
            pid   = $procId
            app   = $app
            title = $title
            x     = $rect.Left
            y     = $rect.Top
            w     = $w
            h     = $hgt
        })
        return $true
    }
    [void][ODWin32]::EnumWindows($cb, [IntPtr]::Zero)
    return $list
}

function Get-OdScreens {
    return [System.Windows.Forms.Screen]::AllScreens | ForEach-Object {
        $b = $_.Bounds
        $wa = $_.WorkingArea
        [pscustomobject]@{
            id  = $_.DeviceName
            name = $_.DeviceName
            x   = $b.X; y = $b.Y; w = $b.Width; h = $b.Height
            vx  = $wa.X; vy = $wa.Y; vw = $wa.Width; vh = $wa.Height
        }
    }
}

function Find-AppProcesses([string]$app) {
    $procs = @()
    Get-Process -ErrorAction SilentlyContinue | ForEach-Object {
        $path = $null
        try { $path = $_.Path } catch {}
        $name = $_.ProcessName
        $exe = if ($path) { [System.IO.Path]::GetFileName($path) } else { '' }
        if ($path -eq $app -or $name -eq $app -or $exe -eq $app -or
            ($path -and $path.EndsWith("\$app", [System.StringComparison]::OrdinalIgnoreCase))) {
            $procs += $_
        }
    }
    return $procs
}

if ($Mode -eq 'list') {
    $obj = [pscustomobject]@{
        screens = @(Get-OdScreens)
        windows = @(Get-OdWindows)
    }
    $obj | ConvertTo-Json -Depth 5 -Compress
    exit 0
}

if ($Mode -eq 'restore') {
    if (-not $Plan -or -not (Test-Path $Plan)) { exit 2 }
    $plan = Get-Content -Raw $Plan | ConvertFrom-Json
    $targets = @($plan.targets)
    $grouped = $targets | Group-Object -Property app
    $launched = @(); $failedLaunch = @(); $placed = 0; $failed = 0

    foreach ($g in $grouped) {
        $app = [string]$g.Name
        $rules = @($g.Group)
        $procs = @(Find-AppProcesses $app)
        $wasRunning = $procs.Count -gt 0
        if (-not $wasRunning) {
            try {
                if ([System.IO.Path]::IsPathRooted($app) -and (Test-Path $app)) {
                    Start-Process -FilePath $app | Out-Null
                } else {
                    Start-Process -FilePath 'cmd.exe' -ArgumentList '/c', 'start', '""', $app | Out-Null
                }
            } catch { }
            $deadline = (Get-Date).AddSeconds(10)
            while ((Get-Date) -lt $deadline) {
                Start-Sleep -Milliseconds 250
                $procs = @(Find-AppProcesses $app)
                if ($procs.Count -gt 0) { break }
            }
        }
        if ($procs.Count -eq 0) {
            $failedLaunch += $app
            $failed += $rules.Count
            continue
        }
        if (-not $wasRunning) { $launched += $app }
        Start-Sleep -Milliseconds 400

        $pids = @{}
        foreach ($p in $procs) { $pids[[int]$p.Id] = $true }
        $wins = @(Get-OdWindows | Where-Object { $pids.ContainsKey([int]$_.pid) })
        if ($wins.Count -eq 0) {
            $failed += $rules.Count
            continue
        }
        $used = New-Object 'System.Collections.Generic.HashSet[string]'
        foreach ($rule in $rules) {
            $title = [string]$rule.title
            $win = $null
            if ($title) {
                $win = $wins | Where-Object {
                    $_.title -eq $title -and -not $used.Contains([string]$_.hwnd)
                } | Select-Object -First 1
            }
            if (-not $win) {
                $win = $wins | Where-Object {
                    -not $used.Contains([string]$_.hwnd)
                } | Select-Object -First 1
            }
            if (-not $win) { $failed += 1; continue }
            [void]$used.Add([string]$win.hwnd)
            $ok = [ODWin32]::SetWindowPos(
                [IntPtr]$win.hwnd, [IntPtr]::Zero,
                [int]$rule.x, [int]$rule.y, [int]$rule.w, [int]$rule.h,
                0x0010 -bor 0x0400 -bor 0x0002  # NOACTIVATE|NOZORDER|SHOWWINDOW
            )
            if ($ok) { $placed += 1 } else { $failed += 1 }
        }
    }

    [pscustomobject]@{
        launched      = $launched
        failed_launch = $failedLaunch
        placed        = $placed
        failed        = $failed
    } | ConvertTo-Json -Compress
    exit 0
}

exit 2
