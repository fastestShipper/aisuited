#Requires -Version 5.1
<#
.SYNOPSIS
Mide el arranque y el reposo de aiSuited instalado en un usuario gráfico de QA.

.EXAMPLE
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\reposo-windows.ps1 -Binary C:\qa\aisuited.exe -E2eResult C:\qa\e2e\resultado.json -Output C:\qa\reposo-windows.json

.DESCRIPTION
Ejecutar con el mismo usuario descartable que completó E2E en Windows.
Si E2E usó AISUITED_QA_WEBVIEW2_PROFILE, conserva ese valor en este paso
para reutilizar el perfil con el tour ya completado y el tema guardado.
No usar la computadora durante la medición. La medición no habilita CDP.
Los umbrales de aceptación son opcionales. El resultado distingue el método de
memoria de Windows de la medición PSS hecha por separado en Linux.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Binary,
    [Parameter(Mandatory = $true)][string]$E2eResult,
    [Parameter(Mandatory = $true)][string]$Output,
    [ValidateRange(5, 3600)][int]$Seconds = 300,
    [ValidateRange(1, 30)][int]$SampleSeconds = 5,
    [ValidateRange(1, 120)][int]$StartupTimeoutSeconds = 30,
    [ValidateRange(0, 120)][int]$WarmupSeconds = 5,
    [Nullable[double]]$MaxFirstWindowSeconds,
    [Nullable[double]]$MaxIdleCpuPercentOneCore,
    [Nullable[double]]$MaxPeakPrivateWorkingSetMiB,
    [Nullable[int]]$MaxProcessCount
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$Output = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Output)
if (Test-Path -LiteralPath $Output) { throw "El resultado ya existe: $Output" }
[void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($Output))

$tracked = @{}
$knownTree = @{}
$app = $null
$report = [ordered]@{
    status = "running"
    scenario = "aiSuited instalado, con cuatro manos sintéticas ya importadas por E2E, sin interacción"
    started_at_utc = [DateTime]::UtcNow.ToString("o")
    limits = [ordered]@{
        startup_timeout_seconds = $StartupTimeoutSeconds
        target_idle_seconds = $Seconds
        sample_interval_seconds = $SampleSeconds
        warmup_after_window_seconds = $WarmupSeconds
        max_first_window_seconds = $MaxFirstWindowSeconds
        max_idle_cpu_percent_one_core = $MaxIdleCpuPercentOneCore
        max_peak_private_working_set_mib = $MaxPeakPrivateWorkingSetMiB
        max_process_count = $MaxProcessCount
    }
    measurement_scope = [ordered]@{
        startup = "Desde inmediatamente antes de Process.Start hasta observar MainWindowHandle visible. Sondeo cada 50 ms."
        cpu = "CPU de usuario y kernel acumulada por GetProcessTimes. Una carga de 100% equivale a un núcleo lógico."
        memory = "Suma de Win32_PerfRawData_PerfProc_Process.WorkingSetPrivate por PID, en bytes. Páginas privadas residentes. Métrica de Windows distinta de PSS."
        process_group = "Ejecutable lanzado y descendientes msedgewebview2.exe identificados por PID, padre y fecha de creación."
        sampling = "Los picos solo representan muestras. El CPU de un hijo visto se conserva aunque termine. Un proceso que nace y termina entre muestras puede quedar fuera."
        comparison = "Resultado del runner y perfil sintético usados en esta ejecución. La primera ventana visible no implica primer render completo."
    }
}

function Initialize-NativeCounters {
    Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;

public static class AiSuitedIdleCounters
{
    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern SafeProcessHandle OpenProcess(uint access, bool inherit, uint processId);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool GetProcessTimes(
        SafeProcessHandle process, out long creation, out long exit, out long kernel, out long user
    );

    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr window);

    public static SafeProcessHandle Open(uint processId)
    {
        const uint QueryLimitedInformation = 0x1000;
        SafeProcessHandle handle = OpenProcess(QueryLimitedInformation, false, processId);
        if (handle.IsInvalid)
        {
            int error = Marshal.GetLastWin32Error();
            handle.Dispose();
            throw new Win32Exception(error);
        }
        return handle;
    }

    public static long Cpu100ns(SafeProcessHandle process)
    {
        long creation, exit, kernel, user;
        if (!GetProcessTimes(process, out creation, out exit, out kernel, out user))
            throw new Win32Exception(Marshal.GetLastWin32Error());
        return checked(kernel + user);
    }
}
'@
}

function Get-DescendantSnapshot {
    param([int]$AppId)

    $rows = @(Get-CimInstance -ClassName Win32_Process -Property ProcessId, ParentProcessId, Name, CreationDate)
    $tree = @{}
    foreach ($row in $rows) {
        $key = [int]$row.ProcessId
        if ($key -eq $AppId -or ($knownTree.ContainsKey($key) -and $knownTree[$key] -eq $row.CreationDate)) {
            $tree[$key] = $row
        }
    }
    if (!$tree.ContainsKey($AppId)) { throw "El ejecutable terminó durante la medición." }
    do {
        $previousCount = $tree.Count
        foreach ($row in $rows) {
            $childId = [int]$row.ProcessId
            $parent = [int]$row.ParentProcessId
            if ($tree.ContainsKey($childId) -or !$tree.ContainsKey($parent) -or $null -eq $row.CreationDate) { continue }
            if ($row.CreationDate -ge $tree[$parent].CreationDate) { $tree[$childId] = $row }
        }
    } while ($tree.Count -gt $previousCount)
    foreach ($key in $tree.Keys) { $knownTree[$key] = $tree[$key].CreationDate }
    return $tree
}

function Get-IdleSample {
    param([int]$AppId, [DateTime]$IdleStartUtc, [switch]$Baseline)

    $tree = Get-DescendantSnapshot $AppId
    $selected = @($tree.Values | Where-Object { [int]$_.ProcessId -eq $AppId -or $_.Name -eq "msedgewebview2.exe" })
    $memory = @{}
    foreach ($counter in Get-CimInstance -ClassName Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate) {
        $memory[[int]$counter.IDProcess] = [uint64]$counter.WorkingSetPrivate
    }

    $appBytes = [uint64]0
    $webViewBytes = [uint64]0
    $webViewCount = 0
    $exitedDuringSample = 0
    foreach ($row in $selected) {
        $id = [int]$row.ProcessId
        if (!$memory.ContainsKey($id)) {
            if ($id -ne $AppId -and $null -eq (Get-Process -Id $id -ErrorAction SilentlyContinue)) {
                $exitedDuringSample++
                continue
            }
            throw "Falta el contador WorkingSetPrivate para PID $id. La muestra quedó incompleta."
        }
        if (!$tracked.ContainsKey($id)) {
            try {
                $handle = [AiSuitedIdleCounters]::Open([uint32]$id)
            } catch {
                if ($id -ne $AppId -and $null -eq (Get-Process -Id $id -ErrorAction SilentlyContinue)) {
                    $exitedDuringSample++
                    continue
                }
                throw
            }
            $tracked[$id] = [pscustomobject]@{
                id = $id
                name = [string]$row.Name
                creation_date = $row.CreationDate
                handle = $handle
                baseline_cpu_100ns = [int64]0
                last_cpu_100ns = [int64]0
                baseline_partial = $false
            }
            $record = $tracked[$id]
            $current = [AiSuitedIdleCounters]::Cpu100ns($handle)
            if ($Baseline -or $record.creation_date.ToUniversalTime() -le $IdleStartUtc) {
                $record.baseline_cpu_100ns = $current
                $record.baseline_partial = !$Baseline
            }
        } elseif ($tracked[$id].creation_date -ne $row.CreationDate) {
            throw "Cambió la identidad del PID $id durante la medición."
        }
        if ($id -eq $AppId) { $appBytes = $memory[$id] }
        else { $webViewBytes += $memory[$id]; $webViewCount++ }
    }
    foreach ($record in $tracked.Values) {
        $record.last_cpu_100ns = [AiSuitedIdleCounters]::Cpu100ns($record.handle)
    }
    return [pscustomobject]@{
        app_private_working_set_bytes = $appBytes
        webview2_private_working_set_bytes = $webViewBytes
        total_private_working_set_bytes = $appBytes + $webViewBytes
        measured_process_count = 1 + $webViewCount
        webview2_process_count = $webViewCount
        excluded_descendant_count = $tree.Count - $selected.Count
        exited_during_sample_count = $exitedDuringSample
    }
}

function Get-MemorySummary {
    param([object[]]$Samples, [string]$Property)

    $stats = $Samples | Measure-Object -Property $Property -Average -Maximum
    [ordered]@{
        initial_bytes = $Samples[0].$Property
        final_bytes = $Samples[-1].$Property
        sampled_mean_bytes = [int64][Math]::Round($stats.Average)
        sampled_peak_bytes = [int64]$stats.Maximum
        sampled_peak_mib = [Math]::Round($stats.Maximum / 1MB, 3)
    }
}

try {
    if ($env:OS -ne "Windows_NT" -or ![Environment]::UserInteractive -or (Get-Process -Id $PID).SessionId -eq 0) {
        throw "Ejecuta la prueba en el escritorio desbloqueado de un usuario Windows de QA."
    }
    foreach ($limit in @($MaxFirstWindowSeconds, $MaxIdleCpuPercentOneCore, $MaxPeakPrivateWorkingSetMiB, $MaxProcessCount)) {
        if ($null -ne $limit -and $limit -le 0) { throw "Los límites de aceptación deben ser mayores que cero." }
    }
    $binaryFile = Get-Item -LiteralPath $Binary
    if ($binaryFile.PSIsContainer -or $binaryFile.Extension -ne ".exe") { throw "Indica el ejecutable .exe instalado de aiSuited." }
    $e2e = Get-Content -LiteralPath $E2eResult -Raw -Encoding UTF8 | ConvertFrom-Json
    $importStep = @($e2e.steps | Where-Object { $_.name -eq "importar_txt_nativo" -and $_.status -eq "passed" })
    if ($e2e.status -ne "passed" -or $e2e.platform -ne "win32" -or $e2e.binary -ne $binaryFile.Name -or
        $e2e.fixture -ne "4 manos sintéticas de PokerStars" -or $importStep.Count -ne 1 -or
        $importStep[0].detail.reportedCounts.added -ne 4) {
        throw "Se requiere el resultado E2E aprobado de Windows para este ejecutable y la muestra sintética."
    }
    $roaming = [Environment]::GetFolderPath([Environment+SpecialFolder]::ApplicationData)
    if ([string]::IsNullOrWhiteSpace($roaming)) { $roaming = $env:APPDATA }
    $database = Join-Path $roaming "app.aisuited.solo.hito1\biblioteca.sqlite3"
    if (!(Test-Path -LiteralPath $database -PathType Leaf)) { throw "La biblioteca E2E no existe en el usuario Windows actual." }
    $processName = [IO.Path]::GetFileNameWithoutExtension($binaryFile.Name)
    $session = (Get-Process -Id $PID).SessionId
    $existing = @(Get-Process -Name $processName -ErrorAction SilentlyContinue | Where-Object { $_.SessionId -eq $session })
    if ($existing.Count) { throw "Cierra aiSuited antes de empezar la medición." }
    if ($env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS -or $env:WEBVIEW2_USER_DATA_FOLDER) {
        throw "Ejecuta sin ajustes auxiliares WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS ni WEBVIEW2_USER_DATA_FOLDER."
    }

    Initialize-NativeCounters
    $windows = Get-CimInstance -ClassName Win32_OperatingSystem -Property Version, BuildNumber
    $report["windows_version"] = [string]$windows.Version
    $report["windows_build"] = [string]$windows.BuildNumber
    $report["logical_processors"] = [Environment]::ProcessorCount
    $report["binary"] = $binaryFile.Name
    $report["binary_bytes"] = $binaryFile.Length
    $report["e2e_finished_at_utc"] = $e2e.finishedAt
    $startInfo = [Diagnostics.ProcessStartInfo]::new($binaryFile.FullName)
    $startInfo.WorkingDirectory = $binaryFile.DirectoryName
    $startInfo.UseShellExecute = $false
    $report["webview2_profile_reused"] = $false
    if ($env:AISUITED_QA_WEBVIEW2_PROFILE) {
        $webViewProfile = Get-Item -LiteralPath $env:AISUITED_QA_WEBVIEW2_PROFILE
        if (!$webViewProfile.PSIsContainer -or !$(
            Get-ChildItem -LiteralPath $webViewProfile.FullName -Force | Select-Object -First 1
        )) {
            throw "AISUITED_QA_WEBVIEW2_PROFILE debe señalar el perfil usado y conservado por E2E."
        }
        $startInfo.EnvironmentVariables["WEBVIEW2_USER_DATA_FOLDER"] = $webViewProfile.FullName
        $report["webview2_profile_reused"] = $true
    }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $app = [Diagnostics.Process]::Start($startInfo)
    $firstWindow = $null
    do {
        $app.Refresh()
        if ($app.HasExited) { throw "aiSuited terminó antes de mostrar la primera ventana." }
        $mainWindow = $app.MainWindowHandle
        if ($mainWindow -ne [IntPtr]::Zero -and [AiSuitedIdleCounters]::IsWindowVisible($mainWindow)) {
            $firstWindow = $clock.Elapsed.TotalSeconds
            break
        }
        Start-Sleep -Milliseconds 50
    } while ($clock.Elapsed.TotalSeconds -lt $StartupTimeoutSeconds)
    if ($null -eq $firstWindow) { throw "No apareció una ventana principal visible dentro del límite." }
    $report["first_window_seconds"] = [Math]::Round($firstWindow, 3)

    Start-Sleep -Seconds $WarmupSeconds
    $samples = [Collections.Generic.List[object]]::new()
    $first = Get-IdleSample $app.Id ([DateTime]::UtcNow) -Baseline
    $idleStart = $clock.Elapsed.TotalSeconds
    $idleStartUtc = [DateTime]::UtcNow
    if ($first.webview2_process_count -eq 0) { throw "No se encontraron descendientes msedgewebview2.exe tras estabilizar." }
    $first | Add-Member -NotePropertyName elapsed_seconds -NotePropertyValue 0
    $samples.Add($first)
    $target = $SampleSeconds
    while ($true) {
        $target = [Math]::Min($target, $Seconds)
        $waitMs = 1000 * ($idleStart + $target - $clock.Elapsed.TotalSeconds)
        if ($waitMs -gt 0) { Start-Sleep -Milliseconds ([int][Math]::Ceiling($waitMs)) }
        if ($app.HasExited) { throw "aiSuited salió durante el intervalo de reposo." }
        $sample = Get-IdleSample $app.Id $idleStartUtc
        $elapsed = $clock.Elapsed.TotalSeconds - $idleStart
        $sample | Add-Member -NotePropertyName elapsed_seconds -NotePropertyValue ([Math]::Round($elapsed, 3))
        $samples.Add($sample)
        if ($elapsed -ge $Seconds) { break }
        $target = [Math]::Max($target + $SampleSeconds, $elapsed)
    }

    $cpuApp100ns = $tracked[$app.Id].last_cpu_100ns - $tracked[$app.Id].baseline_cpu_100ns
    $cpuWebView100ns = [int64]0
    $perProcess = foreach ($record in $tracked.Values | Sort-Object id) {
        $delta = $record.last_cpu_100ns - $record.baseline_cpu_100ns
        if ($record.id -ne $app.Id) { $cpuWebView100ns += $delta }
        [ordered]@{
            pid = $record.id
            image = $record.name
            cpu_ms = [Math]::Round($delta / 10000, 3)
            baseline_partial = $record.baseline_partial
        }
    }
    $cpuTotalMs = ($cpuApp100ns + $cpuWebView100ns) / 10000
    $cpuPercent = 100 * $cpuTotalMs / (1000 * $elapsed)
    $allSamples = $samples.ToArray()
    $peakProcesses = ($allSamples | Measure-Object -Property measured_process_count -Maximum).Maximum
    $totalMemory = Get-MemorySummary $allSamples "total_private_working_set_bytes"
    $report["idle_seconds"] = [Math]::Round($elapsed, 3)
    $report["idle_start_utc"] = $idleStartUtc.ToString("o")
    $report["sample_count"] = $allSamples.Count
    $report["cpu"] = [ordered]@{
        app_ms = [Math]::Round($cpuApp100ns / 10000, 3)
        webview2_ms = [Math]::Round($cpuWebView100ns / 10000, 3)
        total_ms = [Math]::Round($cpuTotalMs, 3)
        mean_percent_one_core = [Math]::Round($cpuPercent, 4)
        per_process = @($perProcess)
    }
    $report["private_working_set"] = [ordered]@{
        app = Get-MemorySummary $allSamples "app_private_working_set_bytes"
        webview2 = Get-MemorySummary $allSamples "webview2_private_working_set_bytes"
        total = $totalMemory
    }
    $report["process_count"] = [ordered]@{
        initial = $first.measured_process_count
        final = $allSamples[-1].measured_process_count
        sampled_peak = [int]$peakProcesses
        observed_unique = $tracked.Count
        final_webview2 = $allSamples[-1].webview2_process_count
        sampled_peak_excluded_descendants = [int](($allSamples | Measure-Object -Property excluded_descendant_count -Maximum).Maximum)
        observed_exits_during_sampling = [int](($allSamples | Measure-Object -Property exited_during_sample_count -Sum).Sum)
    }
    $report["samples"] = $allSamples
    $limitFailures = @(
        if ($null -ne $MaxFirstWindowSeconds -and $firstWindow -gt $MaxFirstWindowSeconds) { "first_window_seconds" }
        if ($null -ne $MaxIdleCpuPercentOneCore -and $cpuPercent -gt $MaxIdleCpuPercentOneCore) { "idle_cpu_percent_one_core" }
        if ($null -ne $MaxPeakPrivateWorkingSetMiB -and $totalMemory.sampled_peak_bytes -gt ($MaxPeakPrivateWorkingSetMiB * 1MB)) { "peak_private_working_set_mib" }
        if ($null -ne $MaxProcessCount -and $peakProcesses -gt $MaxProcessCount) { "sampled_peak_process_count" }
    )
    $report["limit_failures"] = $limitFailures
    $partialBaselines = @($perProcess | Where-Object { $_.baseline_partial }).Count
    $report["incomplete_cpu_baseline_processes"] = $partialBaselines
    if ($partialBaselines) { $report.status = "incomplete" }
    elseif ($limitFailures.Count) { $report.status = "threshold_failed" }
    else { $report.status = "passed" }
} catch {
    $report.status = "failed"
    $report["error"] = $_.Exception.Message
    $report["error_line"] = $_.InvocationInfo.ScriptLineNumber
    $report["error_stack"] = $_.ScriptStackTrace
} finally {
    if ($null -ne $app) {
        try {
            if (!$app.HasExited) {
                [void]$app.CloseMainWindow()
                if (!$app.WaitForExit(5000)) {
                    $app.Kill()
                    [void]$app.WaitForExit(5000)
                    $report["shutdown"] = "terminated_after_close_timeout"
                } else {
                    $report["shutdown"] = "closed_main_window"
                }
            }
        } catch {
            $report["cleanup_error"] = $_.Exception.Message
            $report.status = "failed"
        } finally {
            $app.Dispose()
        }
    }
    foreach ($record in $tracked.Values) { $record.handle.Dispose() }
    $report["finished_at_utc"] = [DateTime]::UtcNow.ToString("o")
    $json = $report | ConvertTo-Json -Depth 8
    [IO.File]::WriteAllText($Output, $json + [Environment]::NewLine, [Text.UTF8Encoding]::new($false))
    Write-Output $Output
}

if ($report.status -ne "passed") { exit 1 }
exit 0
