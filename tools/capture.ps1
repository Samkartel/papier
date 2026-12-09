# Capture la fenetre de Papier en PNG, meme si .NET se trompe de fenetre principale.
# Usage : powershell -NoProfile -File tools\capture.ps1 <sortie.png>

param([string]$Out = "capture.png")

Add-Type @"
using System;
using System.Text;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public class PapierCap {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc cb, IntPtr p);
  public delegate bool EnumWindowsProc(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint f);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }

  public static IntPtr Find(uint[] pids) {
    IntPtr best = IntPtr.Zero; long bestArea = 0;
    EnumWindows((h, p) => {
      uint pid; GetWindowThreadProcessId(h, out pid);
      bool ok = false;
      foreach (var q in pids) if (q == pid) ok = true;
      if (!ok) return true;
      var t = new StringBuilder(256); GetWindowText(h, t, 256);
      if (!IsWindowVisible(h) || t.ToString() != "Papier") return true;
      RECT r; GetWindowRect(h, out r);
      long area = (long)(r.R - r.L) * (r.B - r.T);
      if (area > bestArea) { bestArea = area; best = h; }
      return true;
    }, IntPtr.Zero);
    return best;
  }
}
"@
[PapierCap]::SetProcessDPIAware() | Out-Null
Add-Type -AssemblyName System.Drawing

$pids = @(Get-Process papier -ErrorAction SilentlyContinue | ForEach-Object { [uint32]$_.Id })
if ($pids.Count -eq 0) { Write-Error "Papier n'est pas lance"; exit 1 }

$h = [PapierCap]::Find($pids)
if ($h -eq [IntPtr]::Zero) { Write-Error "Fenetre Papier introuvable"; exit 1 }

$r = New-Object PapierCap+RECT
[PapierCap]::GetWindowRect($h, [ref]$r) | Out-Null
$w = [int]($r.R - $r.L); $ht = [int]($r.B - $r.T)

$bmp = New-Object System.Drawing.Bitmap $w, $ht
$g = [System.Drawing.Graphics]::FromImage($bmp)
$hdc = $g.GetHdc()
$ok = [PapierCap]::PrintWindow($h, $hdc, 2)
$g.ReleaseHdc($hdc)
$g.Dispose()
$target = if ([System.IO.Path]::IsPathRooted($Out)) { $Out } else { Join-Path (Get-Location) $Out }
$bmp.Save($target, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()

Write-Output "capture=$ok ${w}x${ht} -> $Out"
