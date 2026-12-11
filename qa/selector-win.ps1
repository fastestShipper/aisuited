#Requires -Version 5.1
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][int]$AppProcessId,
    [Parameter(Mandatory=$true)][string]$HistoryPath,
    [Parameter(Mandatory=$true)][string]$TitlePrefix
)

$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$file = Get-Item -LiteralPath $HistoryPath
if ($file.PSIsContainer) { throw "El selector requiere el archivo de prueba." }

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class AiSuitedQaPicker
{
    private delegate bool EnumWindowsCallback(IntPtr window, IntPtr state);
    private const int IdOk = 1;
    private const uint GwOwner = 4, GaParent = 1, GaRootOwner = 3, Smto = 3;
    private const uint WmSetText = 0x000C, WmGetText = 0x000D, WmCommand = 0x0111, BmClick = 0x00F5;

    [StructLayout(LayoutKind.Sequential)]
    private struct Rect { public int Left, Top, Right, Bottom; }

    [DllImport("user32.dll")] private static extern bool EnumWindows(EnumWindowsCallback callback, IntPtr state);
    [DllImport("user32.dll")] private static extern bool EnumChildWindows(IntPtr parent, EnumWindowsCallback callback, IntPtr state);
    [DllImport("user32.dll")] private static extern IntPtr GetWindow(IntPtr window, uint command);
    [DllImport("user32.dll")] private static extern IntPtr GetAncestor(IntPtr window, uint flags);
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr window, out int pid);
    [DllImport("user32.dll")] private static extern bool IsWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr window);
    [DllImport("user32.dll")] private static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] public static extern int GetDlgCtrlID(IntPtr window);
    [DllImport("user32.dll")] private static extern IntPtr GetDlgItem(IntPtr dialog, int id);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] private static extern int GetClassName(IntPtr window, StringBuilder text, int capacity);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] private static extern int GetWindowText(IntPtr window, StringBuilder text, int capacity);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "SendMessageTimeoutW", ExactSpelling = true)]
    private static extern IntPtr SetText(IntPtr window, uint message, IntPtr wparam, string text, uint flags, uint ms, out UIntPtr result);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "SendMessageTimeoutW", ExactSpelling = true)]
    private static extern IntPtr ReadText(IntPtr window, uint message, IntPtr capacity, StringBuilder text, uint flags, uint ms, out UIntPtr result);
    [DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW", ExactSpelling = true)]
    private static extern IntPtr Send(IntPtr window, uint message, IntPtr wparam, IntPtr lparam, uint flags, uint ms, out UIntPtr result);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern bool PostMessage(IntPtr window, uint message, IntPtr wparam, IntPtr lparam);

    private static int Pid(IntPtr window)
    {
        int pid;
        GetWindowThreadProcessId(window, out pid);
        return pid;
    }

    public static string ClassOf(IntPtr window)
    {
        var text = new StringBuilder(96);
        GetClassName(window, text, text.Capacity);
        return text.ToString();
    }

    public static string TitleOf(IntPtr window)
    {
        var text = new StringBuilder(144);
        GetWindowText(window, text, text.Capacity);
        return text.ToString().Replace('\r', ' ').Replace('\n', ' ');
    }

    private static IntPtr[] Children(IntPtr parent)
    {
        var result = new List<IntPtr>();
        EnumChildWindows(parent, delegate(IntPtr child, IntPtr state) { result.Add(child); return true; }, IntPtr.Zero);
        return result.ToArray();
    }

    public static IntPtr[] AppWindows(int appPid)
    {
        var result = new List<IntPtr>();
        EnumWindows(delegate(IntPtr window, IntPtr state) {
            if (Pid(window) != appPid && Pid(GetWindow(window, GwOwner)) != appPid
                && Pid(GetAncestor(window, GaRootOwner)) != appPid) return true;
            if (IsWindowVisible(window)) result.Add(window);
            foreach (IntPtr child in Children(window))
                if (IsWindowVisible(child) && ClassOf(child) == "#32770" && !result.Contains(child))
                    result.Add(child);
            return true;
        }, IntPtr.Zero);
        return result.ToArray();
    }

    public static IntPtr FilenameEdit(IntPtr dialog)
    {
        IntPtr best = IntPtr.Zero;
        int bestPriority = 0, bestBottom = int.MinValue;
        foreach (IntPtr child in Children(dialog))
        {
            if (!IsWindowVisible(child) || !IsWindowEnabled(child) || ClassOf(child) != "Edit") continue;
            int priority = 0;
            for (IntPtr parent = child; parent != IntPtr.Zero && parent != dialog; parent = GetAncestor(parent, GaParent))
            {
                int id = GetDlgCtrlID(parent);
                if (id == 1148) priority = 2;
                else if (id == 1001 && priority == 0) priority = 1;
            }
            Rect rect;
            if (priority == 0 || !GetWindowRect(child, out rect)) continue;
            if (priority < bestPriority || (priority == bestPriority && rect.Bottom < bestBottom)) continue;
            best = child;
            bestPriority = priority;
            bestBottom = rect.Bottom;
        }
        return best;
    }

    public static IntPtr OpenButton(IntPtr dialog)
    {
        IntPtr direct = GetDlgItem(dialog, IdOk);
        if (direct != IntPtr.Zero && IsWindowVisible(direct) && ClassOf(direct) == "Button") return direct;
        foreach (IntPtr child in Children(dialog))
            if (GetDlgCtrlID(child) == IdOk && IsWindowVisible(child) && ClassOf(child) == "Button") return child;
        return IntPtr.Zero;
    }

    public static bool SetFilename(IntPtr edit, string path)
    {
        UIntPtr result;
        if (SetText(edit, WmSetText, IntPtr.Zero, path, Smto, 1200, out result) == IntPtr.Zero || result == UIntPtr.Zero)
            return false;
        var text = new StringBuilder(path.Length + 8);
        return ReadText(edit, WmGetText, new IntPtr(text.Capacity), text, Smto, 1200, out result) != IntPtr.Zero
            && String.Equals(text.ToString(), path, StringComparison.OrdinalIgnoreCase);
    }

    public static void PressOpen(IntPtr button)
    {
        UIntPtr result;
        Send(button, BmClick, IntPtr.Zero, IntPtr.Zero, Smto, 1200, out result);
    }

    public static void ConfirmDialog(IntPtr dialog, IntPtr button)
    {
        if (OpenButton(dialog) == button && IsWindowEnabled(button))
            PostMessage(dialog, WmCommand, new IntPtr(IdOk), button);
    }

    public static bool StillOpen(IntPtr dialog) { return IsWindow(dialog) && IsWindowVisible(dialog); }

    public static string Describe(IntPtr[] windows)
    {
        var descriptions = new List<string>();
        foreach (IntPtr window in windows)
        {
            if (descriptions.Count >= 8) break;
            string type = ClassOf(window);
            var controls = new List<string>();
            if (type == "#32770")
                foreach (IntPtr child in Children(window))
                {
                    string item = ClassOf(child) + ":" + GetDlgCtrlID(child);
                    if (controls.Count < 26 && !controls.Contains(item)) controls.Add(item);
                }
            descriptions.Add(String.Format("pid={0},ownerPid={1},{2},título={3},controles=[{4}]",
                Pid(window), Pid(GetWindow(window, GwOwner)), type, TitleOf(window), String.Join(",", controls)));
        }
        return descriptions.Count == 0 ? "(sin ventanas visibles de aiSuited)" : String.Join(" | ", descriptions);
    }
}
'@

function Set-AutomationFilename([IntPtr]$Dialog, [string]$Path) {
    Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
    $automation = [System.Windows.Automation.AutomationElement]
    $root = $automation::FromHandle($Dialog)
    $edit = [System.Windows.Automation.PropertyCondition]::new(
        $automation::ControlTypeProperty, [System.Windows.Automation.ControlType]::Edit
    )
    $scope = [System.Windows.Automation.TreeScope]::Descendants
    foreach ($control in $root.FindAll($scope, $edit)) {
        if ($control.Current.AutomationId -notin @("1148", "1001", "FileNameControlHost")) { continue }
        $value = $null
        if ($control.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$value)) {
            $value.SetValue($Path)
            return $value.Current.Value -eq $Path
        }
    }
    return $false
}

$native = [AiSuitedQaPicker]
$deadline = [DateTime]::UtcNow.AddSeconds(17)
$observed = "(sin ventanas observadas)"
$foundModal = $false
$lastIssue = "no se encontró un diálogo con los controles esperados"
do {
    $windows = @($native::AppWindows($AppProcessId))
    $dialogs = @($windows | Where-Object { $native::ClassOf($_) -eq "#32770" })
    if ($windows.Count -and ($dialogs.Count -or !$foundModal)) {
        $observed = $native::Describe([IntPtr[]]$windows)
        if ($dialogs.Count) { $foundModal = $true }
    }
    $matching = @($dialogs | Where-Object {
        $native::TitleOf($_).StartsWith($TitlePrefix, [StringComparison]::OrdinalIgnoreCase)
    })
    $candidates = if ($matching.Count -gt 0) { $matching } elseif ($dialogs.Count -eq 1) { $dialogs }
    foreach ($dialog in $candidates) {
        $button = $native::OpenButton($dialog)
        if ($button -eq [IntPtr]::Zero) { $lastIssue = "no se encontró el botón nativo IDOK"; continue }
        $edit = $native::FilenameEdit($dialog)
        if ($edit -eq [IntPtr]::Zero) {
            if ($matching.Count -eq 0) { continue }
            try { $filled = Set-AutomationFilename $dialog $file.FullName } catch { $filled = $false }
        } else {
            $filled = $native::SetFilename($edit, $file.FullName)
        }
        if (!$filled) { $lastIssue = "no se pudo encontrar o confirmar el campo de archivo 1148/1001"; continue }
        $title = $native::TitleOf($dialog)
        for ($i = 0; $i -lt 8 -and !$native::IsWindowEnabled($button); $i++) { Start-Sleep -Milliseconds 100 }
        if (!$native::IsWindowEnabled($button)) { $lastIssue = "el botón IDOK no se habilitó"; continue }
        $native::PressOpen($button)
        for ($i = 0; $i -lt 10 -and $native::StillOpen($dialog); $i++) { Start-Sleep -Milliseconds 100 }
        if ($native::StillOpen($dialog)) { $native::ConfirmDialog($dialog, $button) }
        for ($i = 0; $i -lt 12 -and $native::StillOpen($dialog); $i++) { Start-Sleep -Milliseconds 100 }
        if (!$native::StillOpen($dialog)) {
            [Console]::WriteLine($title)
            exit 0
        }
        $lastIssue = "IDOK se invocó, pero el diálogo siguió visible"
        $observed = $native::Describe($native::AppWindows($AppProcessId))
        $deadline = [DateTime]::UtcNow
        break
    }
    Start-Sleep -Milliseconds 150
} while ([DateTime]::UtcNow -lt $deadline)

[Console]::Error.WriteLine("Selector Win32: $lastIssue. Ventanas: $observed")
exit 1
