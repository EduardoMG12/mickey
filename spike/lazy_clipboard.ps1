# Spike for #469, not shipped: takes the Windows clipboard with delayed
# rendering (CF_UNICODETEXT announced, no data), and logs which process
# asks for it and when. -Exclude also sets "ExcludeClipboardContentFromMonitorProcessing"
# and "CanIncludeInClipboardHistory" = 0, the marks password managers use.
# Run in the user's desktop session: powershell -File lazy_clipboard.ps1 [-Exclude] [-Seconds 10]
param([switch]$Exclude, [int]$Seconds = 10)
Add-Type -TypeDefinition @"
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows.Forms;
public class Spike : Form {
    [DllImport("user32.dll")] static extern bool OpenClipboard(IntPtr h);
    [DllImport("user32.dll")] static extern bool CloseClipboard();
    [DllImport("user32.dll")] static extern bool EmptyClipboard();
    [DllImport("user32.dll")] static extern IntPtr SetClipboardData(uint f, IntPtr h);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern uint RegisterClipboardFormat(string n);
    [DllImport("user32.dll")] static extern IntPtr GetOpenClipboardWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("kernel32.dll")] static extern IntPtr GlobalAlloc(uint f, UIntPtr n);
    [DllImport("kernel32.dll")] static extern IntPtr GlobalLock(IntPtr h);
    [DllImport("kernel32.dll")] static extern bool GlobalUnlock(IntPtr h);
    const uint CF_UNICODETEXT = 13;
    const int WM_RENDERFORMAT = 0x305, WM_RENDERALLFORMATS = 0x306, WM_DESTROYCLIPBOARD = 0x307;
    Stopwatch clock = new Stopwatch();
    public bool Exclude;
    public static IntPtr Utf16(string s) {
        byte[] b = System.Text.Encoding.Unicode.GetBytes(s + "\0");
        IntPtr h = GlobalAlloc(2, (UIntPtr)b.Length);
        Marshal.Copy(b, 0, GlobalLock(h), b.Length); GlobalUnlock(h); return h;
    }
    static IntPtr Dword(uint v) {
        IntPtr h = GlobalAlloc(2, (UIntPtr)4);
        Marshal.WriteInt32(GlobalLock(h), (int)v); GlobalUnlock(h); return h;
    }
    public void Take() {
        OpenClipboard(Handle); EmptyClipboard();
        SetClipboardData(CF_UNICODETEXT, IntPtr.Zero);
        if (Exclude) {
            SetClipboardData(RegisterClipboardFormat("ExcludeClipboardContentFromMonitorProcessing"), Dword(0));
            SetClipboardData(RegisterClipboardFormat("CanIncludeInClipboardHistory"), Dword(0));
            SetClipboardData(RegisterClipboardFormat("CanUploadToCloudClipboard"), Dword(0));
        }
        CloseClipboard(); clock.Start();
        Console.WriteLine("offered mickey-spike-469 (exclude marks: " + Exclude + ")");
    }
    string Who() {
        uint pid; IntPtr w = GetOpenClipboardWindow();
        if (w == IntPtr.Zero) return "?";
        GetWindowThreadProcessId(w, out pid);
        try { return pid + " " + Process.GetProcessById((int)pid).ProcessName; } catch { return pid.ToString(); }
    }
    protected override void WndProc(ref Message m) {
        if (m.Msg == WM_RENDERFORMAT) {
            Console.WriteLine(string.Format("{0,6} ms  asked for format {1} by {2}", clock.ElapsedMilliseconds, m.WParam, Who()));
            SetClipboardData(CF_UNICODETEXT, Utf16("mickey-spike-469"));
        } else if (m.Msg == WM_RENDERALLFORMATS) {
            Console.WriteLine(string.Format("{0,6} ms  render all (we are closing)", clock.ElapsedMilliseconds));
        } else if (m.Msg == WM_DESTROYCLIPBOARD) {
            Console.WriteLine(string.Format("{0,6} ms  another copy took the clipboard", clock.ElapsedMilliseconds));
        }
        base.WndProc(ref m);
    }
}
"@ -ReferencedAssemblies System.Windows.Forms
$form = New-Object Spike
$form.Exclude = $Exclude
$null = $form.Handle
$form.Take()
$end = (Get-Date).AddSeconds($Seconds)
while ((Get-Date) -lt $end) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 20 }
"done"
