param(
    [string]$ExePath = "target/release/vxp-desktop.exe",
    [int]$PrimaryPort = 18787,
    [int]$SecondaryPort = 15174
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$sourceExe = Join-Path $root $ExePath
if (-not (Test-Path $sourceExe)) {
    throw "No existe el executable: $sourceExe"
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
    for ($attempt = 0; $attempt -lt 80; $attempt++) {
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
$secondary = $null
try {
    $primaryUrl = "http://127.0.0.1:${PrimaryPort}"
    $secondaryUrl = "http://127.0.0.1:${SecondaryPort}"
    $primaryData = Join-Path $isolated "primary-data"
    New-Item -ItemType Directory -Path $primaryData -Force | Out-Null

    $primary = Start-Process -FilePath $exe -WindowStyle Hidden -PassThru -ArgumentList @(
        "--role", "primary",
        "--listen", "127.0.0.1:${PrimaryPort}",
        "--data-dir", $primaryData
    )
    Wait-ForHttp "$primaryUrl/healthz" | Out-Null
    Wait-ForHttp "$primaryUrl/" | Out-Null

    $secondary = Start-Process -FilePath $exe -WindowStyle Hidden -PassThru -ArgumentList @(
        "--role", "secondary",
        "--listen", "127.0.0.1:${SecondaryPort}",
        "--server-url", $primaryUrl
    )
    Wait-ForHttp "$secondaryUrl/healthz" | Out-Null
    Wait-ForHttp "$secondaryUrl/" | Out-Null
    foreach ($asset in @('/manifest.webmanifest', '/sw.js', '/icon-192.png', '/icon-512.png')) {
        $assetResponse = Invoke-WebRequest -Uri "$secondaryUrl$asset" -UseBasicParsing -TimeoutSec 5
        if ($assetResponse.StatusCode -ne 200 -or $assetResponse.ContentLength -eq 0) {
            throw "El asset PWA embebido no está disponible: $asset"
        }
    }

    if ($primary.HasExited -or $secondary.HasExited) {
        throw "Una de las dos instancias se cerró durante el smoke test"
    }

    $auth = Invoke-RestMethod -Method Post -Uri "$primaryUrl/api/auth/setup" `
        -ContentType "application/json" `
        -Body (@{ username = "admin"; password = "ClavePrueba-2026!" } | ConvertTo-Json)
    $token = $auth.token
    if (-not $token) {
        throw "La primaria no devolvió una sesión"
    }
    $headers = @{ Authorization = "Bearer $token" }
    $product = Invoke-RestMethod -Method Post -Uri "$primaryUrl/api/products" `
        -Headers $headers -ContentType "application/json" `
        -Body (@{
            sku = "DESKTOP-1"
            name = "Producto desktop"
            price_cents = 1250
            stock_on_hand = 4
            low_stock_threshold = 1
        } | ConvertTo-Json)

    # La secundaria reenvía autenticación y lectura a la misma base SQLite.
    $products = Invoke-RestMethod -Uri "$secondaryUrl/api/products" -Headers $headers
    if ($products.Count -ne 1 -or $products[0].sku -ne "DESKTOP-1") {
        throw "La secundaria no vio el producto creado en la primaria"
    }
    $secondaryStatus = Invoke-RestMethod -Uri "$secondaryUrl/api/auth/status"
    if ($secondaryStatus.needs_setup -ne $false) {
        throw "La secundaria no compartió el estado de autenticación de la primaria"
    }

    # El reintento atraviesa el proxy de la secundaria con la misma clave.
    $saleBody = @{
        lines = @(@{
            product_id = $product.id
            quantity = 1
            unit_price_cents = 1250
        })
    } | ConvertTo-Json -Depth 5
    $saleHeaders = @{
        Authorization = "Bearer $token"
        "Idempotency-Key" = "desktop-smoke-sale-1"
    }
    $sale = Invoke-RestMethod -Method Post -Uri "$secondaryUrl/api/sales" `
        -Headers $saleHeaders -ContentType "application/json" -Body $saleBody
    $saleRetry = Invoke-RestMethod -Method Post -Uri "$secondaryUrl/api/sales" `
        -Headers $saleHeaders -ContentType "application/json" -Body $saleBody
    if ($saleRetry.id -ne $sale.id) {
        throw "La secundaria creó una venta duplicada al reintentar"
    }
    $productAfterSale = Invoke-RestMethod -Uri "$secondaryUrl/api/products/$($product.id)" -Headers $headers
    if ($productAfterSale.stock_on_hand -ne 3) {
        throw "El reintento de la venta aplicó existencias dos veces"
    }

    Copy-Item $exe (Join-Path $artifacts "VXP-Portable.exe")
    $evidence = [ordered]@{
        executable = "VXP-Portable.exe"
        portableSingleFile = $true
        peSubsystem = $subsystem
        peSubsystemName = "Windows GUI (sin consola)"
        primary = @{
            processId = $primary.Id
            url = $primaryUrl
            health = "ok"
            webUi = "ok"
        }
        secondary = @{
            processId = $secondary.Id
            url = $secondaryUrl
            healthProxy = "ok"
            webUi = "ok"
            sharedProduct = $products[0].sku
            sharedAuthentication = $true
            pwaAssets = $true
            idempotentSale = $true
            stockAfterRetry = $productAfterSale.stock_on_hand
        }
    }
    $evidence | ConvertTo-Json -Depth 6 | Set-Content -Encoding utf8 (Join-Path $artifacts "desktop-smoke.json")
    Write-Output "Desktop smoke test OK: primaria $($primary.Id), secundaria $($secondary.Id), GUI subsystem $subsystem"
} finally {
    Stop-VxpProcess $secondary
    Stop-VxpProcess $primary
}
