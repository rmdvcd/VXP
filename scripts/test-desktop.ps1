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
$secondaries = @()
try {
    $primaryUrl = "http://127.0.0.1:${PrimaryPort}"
    $primaryData = Join-Path $isolated "primary-data"
    New-Item -ItemType Directory -Path $primaryData -Force | Out-Null

    $primary = Start-Process -FilePath $exe -WindowStyle Hidden -PassThru -ArgumentList @(
        "--role", "primary",
        "--listen", "127.0.0.1:${PrimaryPort}",
        "--data-dir", $primaryData
    )
    Wait-ForHttp "$primaryUrl/healthz" | Out-Null
    Wait-ForHttp "$primaryUrl/" | Out-Null

    $auth = Invoke-RestMethod -Method Post -Uri "$primaryUrl/api/auth/setup" `
        -ContentType "application/json" `
        -Body (@{ username = "admin"; password = "ClavePrueba-2026!" } | ConvertTo-Json)
    $token = $auth.token
    if (-not $token) {
        throw "La primaria no devolvió una sesión"
    }
    $headers = @{ Authorization = "Bearer $token" }
    $initialStock = ($SecondaryCount + 3) * 1000
    $product = Invoke-RestMethod -Method Post -Uri "$primaryUrl/api/products" `
        -Headers $headers -ContentType "application/json" `
        -Body (@{
            sku = "DESKTOP-1"
            name = "Producto desktop"
            price_cents = 1250
            stock_on_hand_milesimas = $initialStock
            low_stock_threshold_milesimas = 1000
        } | ConvertTo-Json)

    $saleBody = @{
        lines = @(@{
            product_id = $product.id
            quantity_milesimas = 1000
            unit_price_cents = 1250
        })
    } | ConvertTo-Json -Depth 5

    for ($index = 0; $index -lt $SecondaryCount; $index++) {
        $port = $SecondaryPort + $index
        $secondaryUrl = "http://127.0.0.1:${port}"
        $secondary = Start-Process -FilePath $exe -WindowStyle Hidden -PassThru -ArgumentList @(
            "--role", "secondary",
            "--listen", "127.0.0.1:${port}",
            "--server-url", $primaryUrl,
            "--data-dir", (Join-Path $isolated "secondary-data-$index")
        )
        $secondaries += [pscustomobject]@{ Process = $secondary; Url = $secondaryUrl; Port = $port }
        Wait-ForHttp "$secondaryUrl/healthz" | Out-Null
        Wait-ForHttp "$secondaryUrl/" | Out-Null
        foreach ($asset in @('/manifest.webmanifest', '/sw.js', '/icon-192.png', '/icon-512.png')) {
            $assetResponse = Invoke-WebRequest -Uri "$secondaryUrl$asset" -UseBasicParsing -TimeoutSec 5
            if ($assetResponse.StatusCode -ne 200 -or $assetResponse.ContentLength -eq 0) {
                throw "El asset PWA embebido no está disponible en $secondaryUrl : $asset"
            }
        }
        if ($primary.HasExited -or $secondary.HasExited) {
            throw "Una instancia se cerró durante el smoke test en el puerto $port"
        }

        # La secundaria reenvía autenticación y lectura a la misma base SQLite.
        $secondaryStatus = Invoke-RestMethod -Uri "$secondaryUrl/api/auth/status"
        if ($secondaryStatus.needs_setup -ne $false) {
            throw "La secundaria $port no compartió el estado de autenticación de la primaria"
        }
        $products = @(Invoke-RestMethod -Uri "$secondaryUrl/api/products" -Headers $headers)
        if ($products.Count -ne 1 -or $products[0].sku -ne "DESKTOP-1") {
            throw "La secundaria $port no vio el producto creado en la primaria"
        }

        # El reintento atraviesa cada proxy secundario con la misma clave.
        $saleHeaders = @{
            Authorization = "Bearer $token"
            "Idempotency-Key" = "desktop-smoke-sale-$($index + 1)"
        }
        $sale = Invoke-RestMethod -Method Post -Uri "$secondaryUrl/api/sales" `
            -Headers $saleHeaders -ContentType "application/json" -Body $saleBody
        $saleRetry = Invoke-RestMethod -Method Post -Uri "$secondaryUrl/api/sales" `
            -Headers $saleHeaders -ContentType "application/json" -Body $saleBody
        if ($saleRetry.id -ne $sale.id) {
            throw "La secundaria $port creó una venta duplicada al reintentar"
        }
        $productAfterSale = Invoke-RestMethod -Uri "$secondaryUrl/api/products/$($product.id)" -Headers $headers
        $expectedStock = $initialStock - (($index + 1) * 1000)
        if ($productAfterSale.stock_on_hand_milesimas -ne $expectedStock) {
            throw "La secundaria $port aplicó existencias incorrectas: $($productAfterSale.stock_on_hand_milesimas), esperado $expectedStock"
        }
    }

    $lastSecondary = $secondaries[$secondaries.Count - 1]
    $finalProduct = Invoke-RestMethod -Uri "$($lastSecondary.Url)/api/products/$($product.id)" -Headers $headers
    if ($finalProduct.stock_on_hand_milesimas -ne 3000) {
        throw "El reintento de las ventas dejó existencias incorrectas: $($finalProduct.stock_on_hand_milesimas)"
    }

    $secondaryEvidence = @()
    for ($index = 0; $index -lt $secondaries.Count; $index++) {
        $secondaryEvidence += [ordered]@{
            processId = $secondaries[$index].Process.Id
            url = $secondaries[$index].Url
            healthProxy = "ok"
            webUi = "ok"
            sharedProduct = "DESKTOP-1"
            sharedAuthentication = $true
            pwaAssets = $true
            idempotentSale = $true
            stockAfterRetryMilesimas = $initialStock - (($index + 1) * 1000)
        }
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
        secondaryCount = $SecondaryCount
        secondary = $secondaryEvidence[0]
        secondaries = $secondaryEvidence
        finalStockAfterRetriesMilesimas = $finalProduct.stock_on_hand_milesimas
    }
    $evidence | ConvertTo-Json -Depth 6 | Set-Content -Encoding utf8 (Join-Path $artifacts "desktop-smoke.json")
    $secondaryIds = ($secondaries | ForEach-Object { $_.Process.Id }) -join ", "
    Write-Output "Desktop smoke test OK: primaria $($primary.Id), $SecondaryCount secundaria(s) [$secondaryIds], GUI subsystem $subsystem"
} finally {
    for ($index = $secondaries.Count - 1; $index -ge 0; $index--) {
        Stop-VxpProcess $secondaries[$index].Process
    }
    Stop-VxpProcess $primary
}
