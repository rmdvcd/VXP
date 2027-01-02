param(
    [string]$ExePath = "target/release/vxp-desktop.exe",
    [int]$PrimaryPort = 18787,
    [int]$SecondaryPort = 15174,
    [ValidateRange(1, 20)]
    [int]$SecondaryCount = 1
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$sourceExe = Join-Path $root $ExePath
if (-not (Test-Path $sourceExe)) {
    throw "No existe el executable: $sourceExe"
}
if ($SecondaryPort + $SecondaryCount - 1 -gt 65535) {
    throw "El rango de puertos secundarios no es válido"
}

$artifacts = Join-Path $root "artifacts"
New-Item -ItemType Directory -Path $artifacts -Force | Out-Null
$isolated = Join-Path $env:TEMP ("vxp-portable-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $isolated -Force | Out-Null
$exe = Join-Path $isolated "VXP-Portable.exe"
Copy-Item $sourceExe $exe

# PE optional-header Subsystem: 2 = Windows GUI, 3 = console.
$bytes = [System.IO.File]::ReadAllBytes($exe)
$peOffset = [System.BitConverter]::ToInt32($bytes, 0x3C)
$subsystem = [System.BitConverter]::ToUInt16($bytes, $peOffset + 24 + 68)
if ($subsystem -ne 2) {
    throw "El EXE de release debe usar subsistema Windows GUI; se obtuvo $subsystem"
}

function Wait-ForHttp {
    param([string]$Url)
    $lastError = $null
    for ($attempt = 0; $attempt -lt 100; $attempt++) {
        try {
            $response = Invoke-WebRequest -Uri $Url -UseBasicParsing -TimeoutSec 2
            if ($response.StatusCode -eq 200) {
                return $response
            }
        } catch {
            $lastError = $_
        }
        Start-Sleep -Milliseconds 250
    }
    throw "No respondió ${Url}: ${lastError}"
}

function Assert-HttpStatus {
    param(
        [string]$Url,
        [int]$Expected,
        [hashtable]$Headers = @{}
    )
    $response = Invoke-WebRequest -Uri $Url -Headers $Headers -UseBasicParsing `
        -SkipHttpErrorCheck -TimeoutSec 5
    if ($response.StatusCode -ne $Expected) {
        throw "${Url} devolvió $($response.StatusCode); se esperaba $Expected"
    }
}

function Append-DesktopLog {
    param([string]$Path, [string]$Target, [string]$Label)
    if ([string]::IsNullOrWhiteSpace($Path) -or -not (Test-Path -LiteralPath $Path)) {
        return
    }
    $text = Get-Content -LiteralPath $Path -Raw
    $entry = "--- $Label ---`n$text`n"
    if (Test-Path -LiteralPath $Target) {
        Add-Content -LiteralPath $Target -Value $entry -Encoding utf8
    } else {
        Set-Content -LiteralPath $Target -Value $entry -Encoding utf8
    }
}

function Stop-VxpProcess {
    param($Process)
    if ($null -eq $Process) {
        return
    }
    try {
        if (-not $Process.HasExited) {
            $Process.CloseMainWindow() | Out-Null
            Start-Sleep -Milliseconds 500
            if (-not $Process.HasExited) {
                $Process.Kill()
            }
            $Process.WaitForExit()
        }
    } catch {
        try { $Process.Kill() } catch {}
    } finally {
        $Process.Dispose()
    }
}

$primary = $null
$primaryLog = $null
$primaryErrorLog = $null
$secondaries = @()
try {
    $primaryUrl = "http://127.0.0.1:${PrimaryPort}"
    $primaryData = Join-Path $isolated "primary-data"
    New-Item -ItemType Directory -Path $primaryData -Force | Out-Null

    $primaryLog = Join-Path $isolated "primary.log"
    $primaryErrorLog = Join-Path $isolated "primary.stderr"
    $primary = Start-Process -FilePath $exe -WindowStyle Hidden -PassThru -ArgumentList @(
        "--role", "primary",
        "--listen", "127.0.0.1:${PrimaryPort}",
        "--data-dir", $primaryData
    ) -RedirectStandardOutput $primaryLog -RedirectStandardError $primaryErrorLog
    Wait-ForHttp "$primaryUrl/healthz" | Out-Null
    Wait-ForHttp "$primaryUrl/" | Out-Null
    foreach ($asset in @('/icon-192.png', '/icon-512.png', '/favicon.svg')) {
        $assetResponse = Invoke-WebRequest -Uri "$primaryUrl$asset" -UseBasicParsing -TimeoutSec 5
        if ($assetResponse.StatusCode -ne 200 -or $assetResponse.ContentLength -eq 0) {
            throw "El asset embebido no está disponible en la primaria: $asset"
        }
    }

    $initialStatus = Invoke-RestMethod -Uri "$primaryUrl/api/auth/status"
    if ($initialStatus.needs_setup -ne $false -or $initialStatus.needs_owner_setup -ne $true) {
        throw "La primaria no presentó el Admin de fábrica y el alta pendiente del Jefe"
    }
    $auth = Invoke-RestMethod -Method Post -Uri "$primaryUrl/api/auth/login" `
        -ContentType "application/json" `
        -Body (@{ username = "admin"; password = "910409" } | ConvertTo-Json)
    $token = $auth.token
    if (-not $token) {
        throw "La primaria no devolvió una sesión"
    }
    $headers = @{ Authorization = "Bearer $token" }
    $ownerAuth = Invoke-RestMethod -Method Post -Uri "$primaryUrl/api/auth/owner-setup" `
        -ContentType "application/json" `
        -Body (@{
            admin_username = "admin"
            admin_password = "910409"
            username = "jefe-desktop"
            password = "123456"
            password_confirmation = "123456"
        } | ConvertTo-Json)
    if ($ownerAuth.user.role -ne "jefe") {
        throw "owner-setup no creó una cuenta Jefe separada"
    }
    $jefeHeaders = @{ Authorization = "Bearer $($ownerAuth.token)" }
    $configuredStatus = Invoke-RestMethod -Uri "$primaryUrl/api/auth/status"
    if ($configuredStatus.needs_owner_setup -ne $false) {
        throw "El Jefe quedó pendiente después de owner-setup"
    }

    $product = Invoke-RestMethod -Method Post -Uri "$primaryUrl/api/products" `
        -Headers $jefeHeaders -ContentType "application/json" `
        -Body (@{
            sku = "DESKTOP-1"
            name = "Producto Desktop"
            price_cents = 1250
            stock_on_hand_milesimas = 4000
            low_stock_threshold_milesimas = 1000
        } | ConvertTo-Json)
    if ($product.sku -ne "DESKTOP-1") {
        throw "La primaria no creó el producto comercial de prueba"
    }

    # Desktop launches only its server launcher; the PWA remains external.
    $createdUser = Invoke-RestMethod -Method Post -Uri "$primaryUrl/api/users" `
        -Headers $jefeHeaders -ContentType "application/json" `
        -Body (@{
            username = "operador-desktop"
            password = "1234"
            role = "vendedor"
        } | ConvertTo-Json)
    if ($createdUser.username -ne "operador-desktop") {
        throw "La primaria no creó el usuario de prueba"
    }
    $restrictedAdmin = Invoke-RestMethod -Method Post -Uri "$primaryUrl/api/users" `
        -Headers $headers -ContentType "application/json" `
        -Body (@{
            username = "admin-sin-panel"
            password = "123456"
            role = "admin"
            permissions = [string[]]@("sales")
        } | ConvertTo-Json)
    if ($restrictedAdmin.role -ne "admin") {
        throw "El usuario de prueba perdió el rol admin"
    }
    if (@($restrictedAdmin.permissions) -contains "administration") {
        throw "El usuario de prueba recibió administration indebidamente"
    }
    $operatorAuth = Invoke-RestMethod -Method Post -Uri "$primaryUrl/api/auth/login" `
        -ContentType "application/json" `
        -Body (@{ username = "operador-desktop"; password = "1234" } | ConvertTo-Json)
    $operatorHeaders = @{ Authorization = "Bearer $($operatorAuth.token)" }
    $restrictedAdminAuth = Invoke-RestMethod -Method Post -Uri "$primaryUrl/api/auth/login" `
        -ContentType "application/json" `
        -Body (@{ username = "admin-sin-panel"; password = "123456" } | ConvertTo-Json)
    $restrictedAdminHeaders = @{ Authorization = "Bearer $($restrictedAdminAuth.token)" }
    $me = Invoke-RestMethod -Uri "$primaryUrl/api/me" -Headers $headers
    if ($me.active -ne $true) {
        throw "La API no confirmó que el administrador está activo"
    }
    if (@($me.permissions) -notcontains "administration") {
        throw "La API no devolvió el permiso administration"
    }
    # La sesión, las sucursales y los ajustes compartidos no exigen
    # administration; usuarios, auditoría y respaldos sí.
    foreach ($limitedHeaders in @($restrictedAdminHeaders, $operatorHeaders)) {
        $limitedMe = Invoke-RestMethod -Uri "$primaryUrl/api/me" -Headers $limitedHeaders
        if (@($limitedMe.permissions) -contains "administration") {
            throw "Una sesión limitada ganó administration"
        }
        Assert-HttpStatus "$primaryUrl/api/users" 403 $limitedHeaders
        Assert-HttpStatus "$primaryUrl/api/audit" 403 $limitedHeaders
        Assert-HttpStatus "$primaryUrl/api/backup" 403 $limitedHeaders
        Assert-HttpStatus "$primaryUrl/api/branches" 200 $limitedHeaders
        Assert-HttpStatus "$primaryUrl/api/settings" 200 $limitedHeaders
    }
    foreach ($path in @('/api/products', '/api/sales', '/api/sync/changes?since=0', '/api/audit', '/api/backup', '/ventas', '/ventas.html', '/reportes', '/reportes.html', '/productos.html', '/sw.js', '/manifest.webmanifest', '/spa.html')) {
        Assert-HttpStatus "$primaryUrl$path" 200 $headers
    }
    $primaryProducts = @(Invoke-RestMethod -Uri "$primaryUrl/api/products" -Headers $headers)
    if (@($primaryProducts | Where-Object { $_.sku -eq "DESKTOP-1" }).Count -ne 1) {
        throw "La primaria no conservó el producto comercial"
    }

    for ($index = 0; $index -lt $SecondaryCount; $index++) {
        $port = $SecondaryPort + $index
        $secondaryUrl = "http://127.0.0.1:${port}"
        $secondaryData = Join-Path $isolated "secondary-data-$index"
        $secondaryLog = Join-Path $isolated "secondary-$index.log"
        $secondaryErrorLog = Join-Path $isolated "secondary-$index.stderr"
        $secondary = Start-Process -FilePath $exe -WindowStyle Hidden -PassThru -ArgumentList @(
            "--role", "secondary",
            "--listen", "127.0.0.1:${port}",
            "--server-url", $primaryUrl,
            "--data-dir", $secondaryData
        ) -RedirectStandardOutput $secondaryLog -RedirectStandardError $secondaryErrorLog
        $secondaries += [pscustomobject]@{
            Process = $secondary
            Url = $secondaryUrl
            Port = $port
            Log = $secondaryLog
            ErrorLog = $secondaryErrorLog
        }
        Wait-ForHttp "$secondaryUrl/healthz" | Out-Null
        Wait-ForHttp "$secondaryUrl/" | Out-Null
        if (Test-Path $secondaryData) {
            throw "La secundaria $port creó SQLite o caché en $secondaryData"
        }
        foreach ($asset in @('/icon-192.png', '/icon-512.png', '/favicon.svg', '/sw.js', '/manifest.webmanifest', '/spa.html')) {
            $assetResponse = Invoke-WebRequest -Uri "$secondaryUrl$asset" -UseBasicParsing -TimeoutSec 5
            if ($assetResponse.StatusCode -ne 200 -or $assetResponse.ContentLength -eq 0) {
                throw "El asset PWA no está disponible en $secondaryUrl : $asset"
            }
        }
        foreach ($path in @('/usuarios', '/ventas', '/reportes')) {
            Assert-HttpStatus "$secondaryUrl$path" 200 $headers
        }
        if ($primary.HasExited -or $secondary.HasExited) {
            throw "Una instancia se cerró durante el smoke test en el puerto $port"
        }

        # La secundaria proxifica usuarios y ajustes a la misma base SQLite.
        $secondaryStatus = Invoke-RestMethod -Uri "$secondaryUrl/api/auth/status"
        if ($secondaryStatus.needs_setup -ne $false -or $secondaryStatus.needs_owner_setup -ne $false) {
            throw "La secundaria $port no compartió el estado de autenticación de la primaria"
        }
        $users = @(Invoke-RestMethod -Uri "$secondaryUrl/api/users" -Headers $headers)
        if (@($users | Where-Object { $_.username -eq "operador-desktop" }).Count -ne 1) {
            throw "La secundaria $port no vio el usuario creado en la primaria"
        }
        $jefeUsers = @(Invoke-RestMethod -Uri "$secondaryUrl/api/users?limit=50&offset=0" -Headers $jefeHeaders)
        if (@($jefeUsers | Where-Object { $_.username -eq "admin" }).Count -ne 0) {
            throw "La secundaria $port expuso la cuenta bootstrap admin a Jefe"
        }
        if (@($jefeUsers | Where-Object { $_.username -eq "admin-sin-panel" }).Count -ne 1) {
            throw "La secundaria $port retiró otra cuenta Admin de la lista de Jefe"
        }
        $pagedUsers = Invoke-WebRequest -Uri "$secondaryUrl/api/users?limit=1&offset=0" -Headers $headers -UseBasicParsing -TimeoutSec 5
        if ($pagedUsers.StatusCode -ne 200 -or $pagedUsers.Headers['X-Limit'] -ne '1' -or $pagedUsers.Headers['X-Offset'] -ne '0' -or -not $pagedUsers.Headers['X-Total-Count']) {
            throw "La secundaria $port no conservó las cabeceras de paginación"
        }
        $settings = Invoke-RestMethod -Uri "$secondaryUrl/api/settings" -Headers $headers
        if (-not $settings.currency) {
            throw "La secundaria $port no leyó los ajustes de la primaria"
        }
        $secondaryMe = Invoke-RestMethod -Uri "$secondaryUrl/api/me" -Headers $headers
        if ($secondaryMe.active -ne $true) {
            throw "La secundaria $port no confirmó que el usuario está activo"
        }
        if (@($secondaryMe.permissions) -notcontains "administration") {
            throw "La secundaria $port no conservó el permiso administration"
        }

        # Los permisos administrativos se aplican por el servidor, no por una
        # allowlist del proxy. Los clientes comerciales conservan sus rutas.
        foreach ($limitedHeaders in @($operatorHeaders, $restrictedAdminHeaders)) {
            $limitedMe = Invoke-RestMethod -Uri "$secondaryUrl/api/me" -Headers $limitedHeaders
            if (@($limitedMe.permissions) -contains "administration") {
                throw "La secundaria $port concedió administration a una sesión limitada"
            }
            Assert-HttpStatus "$secondaryUrl/api/users" 403 $limitedHeaders
            Assert-HttpStatus "$secondaryUrl/api/audit" 403 $limitedHeaders
            Assert-HttpStatus "$secondaryUrl/api/backup" 403 $limitedHeaders
            Assert-HttpStatus "$secondaryUrl/api/branches" 200 $limitedHeaders
            Assert-HttpStatus "$secondaryUrl/api/settings" 200 $limitedHeaders
        }
        foreach ($path in @('/api/products', '/api/sales', '/api/sync/changes?since=0', '/api/audit', '/api/backup', '/ventas', '/ventas.html', '/reportes', '/reportes.html', '/productos.html')) {
            Assert-HttpStatus "$secondaryUrl$path" 200 $headers
        }
        $secondaryProducts = @(Invoke-RestMethod -Uri "$secondaryUrl/api/products" -Headers $headers)
        if (@($secondaryProducts | Where-Object { $_.sku -eq "DESKTOP-1" }).Count -ne 1) {
            throw "La secundaria $port no compartió el producto comercial"
        }
    }

    $secondaryEvidence = @()
    for ($index = 0; $index -lt $secondaries.Count; $index++) {
        $secondaryEvidence += [ordered]@{
            processId = $secondaries[$index].Process.Id
            url = $secondaries[$index].Url
            healthProxy = "ok"
            webUi = "ok"
            sharedUser = "operador-desktop"
            sharedAuthentication = $true
            sharedSettings = $true
            administrationRequiredForUsersAuditAndBackup = $true
            sessionBranchesAndSettingsAvailableToAuthenticatedUsers = $true
            roleAloneIsNotEnough = $true
            localDatabaseCreated = $false
            commercialWebAvailable = $true
            commercialApiAvailable = $true
            pwaAssetsAvailable = $true
            sharedCommercialProduct = "DESKTOP-1"
            proxyAssets = $true
        }
    }

    Copy-Item $exe (Join-Path $artifacts "VXP-Portable.exe")
    $evidence = [ordered]@{
        executable = "VXP-Portable.exe"
        portableSingleFile = $true
        peSubsystem = $subsystem
        peSubsystemName = "Windows GUI (sin consola)"
        scope = "Servidor completo para Desktop, PWA y clientes móviles"
        primary = @{
            processId = $primary.Id
            url = $primaryUrl
            health = "ok"
            webUi = "ok"
            commercialRoutesAvailable = $true
        }
        secondaryCount = $SecondaryCount
        secondary = $secondaryEvidence[0]
        secondaries = $secondaryEvidence
        trayValidation = "Requiere revisión manual en Windows; no lo certifica este smoke HTTP"
    }
    $evidence | ConvertTo-Json -Depth 6 | Set-Content -Encoding utf8 (Join-Path $artifacts "desktop-smoke.json")
    $secondaryIds = ($secondaries | ForEach-Object { $_.Process.Id }) -join ", "
    Write-Output "Desktop smoke test OK: servidor completo y datos comerciales compartidos; primaria $($primary.Id), $SecondaryCount secundaria(s) [$secondaryIds], GUI subsystem $subsystem"
} finally {
    for ($index = $secondaries.Count - 1; $index -ge 0; $index--) {
        Stop-VxpProcess $secondaries[$index].Process
    }
    Stop-VxpProcess $primary

    # El workflow publica estos archivos incluso cuando una prueba falla.
    Append-DesktopLog $primaryLog (Join-Path $artifacts "desktop-primary.log") "primary stdout"
    Append-DesktopLog $primaryErrorLog (Join-Path $artifacts "desktop-primary.log") "primary stderr"
    foreach ($item in $secondaries) {
        Append-DesktopLog $item.Log (Join-Path $artifacts "desktop-secondary.log") "secondary $($item.Port) stdout"
        Append-DesktopLog $item.ErrorLog (Join-Path $artifacts "desktop-secondary.log") "secondary $($item.Port) stderr"
    }
}
