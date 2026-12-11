# Prueba el conector MCP con el aisuited.exe instalado, como lo arranca un agente:
# por tuberías, sin consola (el ejecutable de Windows es de subsistema gráfico).
param([Parameter(Mandatory)][string]$Binary)
$ErrorActionPreference = 'Stop'
$utf8 = [System.Text.UTF8Encoding]::new($false)
$psi = [System.Diagnostics.ProcessStartInfo]::new($Binary)
$psi.ArgumentList.Add('mcp')
$psi.ArgumentList.Add('--ejemplo')
$psi.UseShellExecute = $false
$psi.RedirectStandardInput = $true
$psi.RedirectStandardOutput = $true
$psi.StandardInputEncoding = $utf8
$psi.StandardOutputEncoding = $utf8
$server = [System.Diagnostics.Process]::Start($psi)
function Pedir([int]$Id, [string]$Method, $Params) {
    $line = @{ jsonrpc = '2.0'; id = $Id; method = $Method; params = $Params } | ConvertTo-Json -Compress -Depth 10
    $server.StandardInput.WriteLine($line)
    $server.StandardInput.Flush()
    $read = $server.StandardOutput.ReadLineAsync()
    if (-not $read.Wait(30000)) { throw "El conector no respondió a $Method." }
    $answer = $read.Result | ConvertFrom-Json
    if ($answer.id -ne $Id) { throw "Respuesta inesperada a ${Method}: $($read.Result)" }
    return $answer.result
}
function Herramienta([int]$Id, [string]$Name, $Arguments) {
    $result = Pedir $Id 'tools/call' @{ name = $Name; arguments = $Arguments }
    if ($result.isError) { throw "${Name}: $($result.content[0].text)" }
    return $result.content[0].text | ConvertFrom-Json
}
try {
    $init = Pedir 1 'initialize' @{ protocolVersion = '2025-06-18'; capabilities = @{}; clientInfo = @{ name = 'qa'; version = '1' } }
    if ($init.serverInfo.name -ne 'aisuited') { throw "initialize: $($init | ConvertTo-Json -Compress)" }
    $estado = Herramienta 2 'estado' @{}
    if ($estado.manos -ne 5) { throw "Se esperaban 5 manos de ejemplo y hay $($estado.manos)." }
    $manos = Herramienta 3 'buscar_manos' @{ filtro = @{ riverCallLost = $true } }
    if ($manos.total -ne 2) { throw "Se esperaban 2 manos con river pagado y perdido y hay $($manos.total)." }
    $server.StandardInput.Close()
    if (-not $server.WaitForExit(15000)) { throw 'El conector no terminó al cerrarse la entrada.' }
    if ($server.ExitCode -ne 0) { throw "El conector terminó con el código $($server.ExitCode)." }
    if (Test-Path -LiteralPath (Split-Path -Parent $estado.biblioteca)) { throw 'Quedó la biblioteca temporal de ejemplo.' }
} finally {
    if (-not $server.HasExited) { $server.Kill() }
}
$config = (& $Binary mcp config | Out-String)
if ($config -notmatch 'claude mcp add --scope user aisuited --' -or $config -notmatch '\[mcp_servers\.aisuited\]') {
    throw "aisuited mcp config no mostró la configuración: $config"
}
'Conector MCP en Windows: initialize, estado (5 manos), buscar_manos (2), cierre limpio y configuración.'
