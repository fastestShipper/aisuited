[CmdletBinding()]
param(
    # El ejecutable ya instalado, o bien -InstallUrl y -BaseUrl para que el usuario de QA lo
    # instale él mismo con «irm URL | iex» (sin permisos de administrador) y pruebe lo instalado.
    [string]$Binary,
    [Parameter(Mandatory)][string]$Results,
    [string]$InstallUrl,
    [string]$BaseUrl,
    [switch]$Lite,
    [switch]$Measure,
    [switch]$Child
)
if (!$Binary -and !$InstallUrl) { throw 'Indica -Binary o -InstallUrl.' }

$ErrorActionPreference = 'Stop'
if ($Child) {
    $principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
    $level = (& whoami /groups | Select-String 'S-1-16-')
    $level | Set-Content (Join-Path (Split-Path $Results) 'nivel.txt') -Encoding utf8
    if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator) -or $level -match 'S-1-16-(12288|16384)') {
        throw 'La validación requiere un usuario sin privilegios administrativos.'
    }
    $sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    $profileKey = "HKLM:/SOFTWARE/Microsoft/Windows NT/CurrentVersion/ProfileList/$sid"
    $env:USERPROFILE = (Get-ItemProperty -LiteralPath $profileKey).ProfileImagePath
    $env:APPDATA = Join-Path $env:USERPROFILE 'AppData/Roaming'
    $env:LOCALAPPDATA = Join-Path $env:USERPROFILE 'AppData/Local'
    $env:TEMP = Join-Path $env:LOCALAPPDATA 'Temp'
    $env:TMP = $env:TEMP
    foreach ($directory in @($env:APPDATA,$env:LOCALAPPDATA,$env:TEMP)) { [void][IO.Directory]::CreateDirectory($directory) }
    $env:AISUITED_QA_WEBVIEW2_PROFILE = Join-Path (Split-Path $Results) 'perfil-webview'
    if ($InstallUrl) {
        # Como lo haría una persona: irm URL | iex, con un usuario sin permisos de administrador.
        $name = if ($Lite) { 'aiSuited Lite' } else { 'aiSuited' }
        $env:AISUITED_BASE_URL = $BaseUrl
        $log = Join-Path (Split-Path $Results) 'instalacion.txt'
        try { $salida = Invoke-RestMethod -Uri $InstallUrl | Invoke-Expression *>&1 | Out-String }
        catch { "ERROR: $_" | Set-Content $log -Encoding utf8; throw }
        $salida | Set-Content $log -Encoding utf8
        $exeName = if ($Lite) { 'aisuited-lite.exe' } else { 'aisuited.exe' }
        $Binary = Join-Path (Join-Path $env:LOCALAPPDATA $name) $exeName
        if (!(Test-Path -LiteralPath $Binary)) { throw "El instalador no dejó $Binary" }
        $uninstall = @(Get-ChildItem 'HKCU:/Software/Microsoft/Windows/CurrentVersion/Uninstall' -ErrorAction SilentlyContinue |
            ForEach-Object { Get-ItemProperty $_.PSPath } | Where-Object { $_.DisplayName -eq $name })
        if ($uninstall.Count -ne 1) { throw "Se esperaba una entrada de desinstalación de $name para este usuario (HKCU), hay $($uninstall.Count)" }
        $shortcut = @(Get-ChildItem (Join-Path $env:APPDATA 'Microsoft/Windows/Start Menu/Programs') -Recurse -Filter "$name.lnk" -ErrorAction SilentlyContinue)
        [ordered]@{
            nombre = $name; programa = $Binary; version = $uninstall[0].DisplayVersion
            desinstalar = $uninstall[0].UninstallString; accesoInicio = [bool]$shortcut.Count
            sha256 = (& { $h = [Security.Cryptography.SHA256]::Create(); try { -join ($h.ComputeHash([IO.File]::ReadAllBytes($Binary)) | ForEach-Object { $_.ToString('x2') }) } finally { $h.Dispose() } })
        } | ConvertTo-Json | Set-Content (Join-Path (Split-Path $Results) 'instalacion.json') -Encoding utf8
        if (!$shortcut.Count) { throw "Falta el acceso de $name en el menú Inicio del usuario" }
    }
    $python = (Get-Content (Join-Path $PSScriptRoot 'python-ci.txt') -Raw).Trim()
    $e2e = @((Join-Path $PSScriptRoot 'e2e.py'), '--binary', $Binary, '--results', $Results, '--windows-native-drop')
    if ($Lite) { $e2e += '--lite' }
    & $python @e2e
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    if ($InstallUrl) {
        # El conector MCP del programa instalado, arrancado por tuberías como lo hace un agente.
        $mcp = @((Join-Path $PSScriptRoot 'mcp-instalado.py'), $Binary)
        if ($Lite) { $mcp += '--lite' }
        & $python @mcp *>&1 | Set-Content (Join-Path (Split-Path $Results) 'mcp.txt') -Encoding utf8
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    if ($Measure) {
        & (Join-Path $PSScriptRoot 'reposo-windows.ps1') -Binary $Binary -E2eResult (Join-Path $Results 'resultado.json') -Output (Join-Path $Results 'reposo-windows.json')
        exit $LASTEXITCODE
    }
    exit 0
}

if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Este ayudante crea un usuario temporal y requiere un runner alojado por GitHub.'
}
$destination = [IO.Path]::GetFullPath($Results)
$box = Join-Path $env:PUBLIC ('aisuited-qa-' + [Guid]::NewGuid().ToString('N'))
$account = 'aisuitedestudio'
$password = ConvertTo-SecureString (([Guid]::NewGuid().ToString('N')) + 'aA!7') -AsPlainText -Force
$user = New-LocalUser -Name $account -Password $password -Description 'Usuario temporal del runner privado de aiSuited'
try {
    $work = New-Item -ItemType Directory -Path $box
    $suite = New-Item -ItemType Directory -Path (Join-Path $box 'qa')
    $data = New-Item -ItemType Directory -Path (Join-Path $box 'estudio')
    Copy-Item "$PSScriptRoot/*.py","$PSScriptRoot/*.ps1" $suite.FullName
    (Get-Command python.exe).Source | Set-Content (Join-Path $suite.FullName 'python-ci.txt')
    $sid = '*' + $user.SID.Value
    & icacls.exe $data.FullName /grant ("${sid}:(OI)(CI)M") | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'No se pudo preparar el espacio del usuario de prueba' }
    if ($Binary) {
        & icacls.exe (Split-Path $Binary) /grant ("${sid}:(OI)(CI)RX") | Out-Null
        if ($LASTEXITCODE -ne 0) { throw 'No se pudo dar acceso al instalador extraído' }
    }
    $childScript = Join-Path $suite.FullName 'usuario-windows.ps1'
    $resultPath = Join-Path $data.FullName 'resultado'
    $parameters = "-NoProfile -ExecutionPolicy Bypass -File `"$childScript`" -Child -Results `"$resultPath`""
    if ($Binary) { $parameters += " -Binary `"$Binary`"" }
    if ($InstallUrl) { $parameters += " -InstallUrl `"$InstallUrl`" -BaseUrl `"$BaseUrl`"" }
    if ($Lite) { $parameters += ' -Lite' }
    if ($Measure) { $parameters += ' -Measure' }
    $credential = [PSCredential]::new("$env:COMPUTERNAME\$account",$password)
    # Windows PowerShell 5.1 abierto desde pwsh 7 hereda su PSModulePath y carga módulos de la 7
    # (falta Get-FileHash, entre otros). La sesión de prueba arranca con la ruta de la máquina, como
    # la de una persona que abre PowerShell.
    $modulePath = $env:PSModulePath
    $env:PSModulePath = [Environment]::GetEnvironmentVariable('PSModulePath', 'Machine')
    try {
        $process = Start-Process powershell.exe -ArgumentList $parameters -Credential $credential -LoadUserProfile -WorkingDirectory $work.FullName -PassThru -RedirectStandardOutput "$box/stdout.txt" -RedirectStandardError "$box/stderr.txt"
    } finally { $env:PSModulePath = $modulePath }
    if (!$process.WaitForExit(600000)) { $process.Kill(); throw 'Tiempo agotado al validar la sesión de Windows' }
    $exitCode = $process.ExitCode
    if (!(Test-Path "$resultPath/resultado.json")) { throw "El usuario de QA salió sin guardar el recorrido ($exitCode)" }
    $report = Get-Content "$resultPath/resultado.json" -Encoding utf8 -Raw | ConvertFrom-Json
    if ($report.status -ne 'passed') { throw "Falló la validación del instalador ($exitCode): $($report.error)" }
    if ($Measure) {
        $idle = Get-Content "$resultPath/reposo-windows.json" -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($idle.status -ne 'passed') { throw "Medición de reposo: $($idle.status) $($idle.error)" }
    }
    if ($exitCode -ne 0) { throw "El proceso de verificación devolvió $exitCode" }
} finally {
    [void][IO.Directory]::CreateDirectory($destination)
    if (Test-Path "$box/estudio/resultado") { Copy-Item "$box/estudio/resultado/*" $destination -Recurse -Force }
    foreach ($file in @('stdout.txt','stderr.txt','estudio/nivel.txt','estudio/instalacion.txt','estudio/instalacion.json','estudio/mcp.txt')) {
        if (Test-Path "$box/$file") { Copy-Item "$box/$file" $destination; Get-Content "$box/$file" | Select-Object -Last 8 }
    }
    Remove-LocalUser -SID $user.SID
    if (Test-Path -LiteralPath $box) { Remove-Item -LiteralPath $box -Recurse -Force }
}
