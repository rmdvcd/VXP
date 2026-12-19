package com.vxp.app

import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.platform.LocalContext
import com.journeyapps.barcodescanner.CaptureActivity
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun VxpApp() {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var mode by rememberSaveable { mutableStateOf("secondary") }
    var baseUrl by rememberSaveable { mutableStateOf("http://10.0.2.2:8787") }
    var databasePath by remember {
        mutableStateOf(File(context.filesDir, "vxp-primary.db").absolutePath)
    }
    var pairingToken by rememberSaveable { mutableStateOf("") }
    var deviceName by rememberSaveable { mutableStateOf("Android") }
    var deviceToken by rememberSaveable { mutableStateOf("") }
    var username by rememberSaveable { mutableStateOf("admin") }
    var password by rememberSaveable { mutableStateOf("") }
    var token by rememberSaveable { mutableStateOf("") }
    var products by remember { mutableStateOf<List<Product>>(emptyList()) }
    var sales by remember { mutableStateOf<List<Sale>>(emptyList()) }
    var summary by remember { mutableStateOf<Summary?>(null) }
    var loading by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var status by remember { mutableStateOf("Modo secundario: conéctate al móvil primario.") }

    fun applyScannedValue(value: String) {
        val uri = Uri.parse(value)
        val scannedToken = uri.getQueryParameter("token")
        val server = uri.getQueryParameter("server")
        if (!scannedToken.isNullOrBlank()) pairingToken = scannedToken
        if (!server.isNullOrBlank()) baseUrl = server
        status = if (scannedToken.isNullOrBlank()) "El QR no contiene un token VXP." else "QR leído; registra la conexión."
    }

    val scanLauncher = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        val value = result.data?.getStringExtra("SCAN_RESULT")
        if (!value.isNullOrBlank()) applyScannedValue(value)
    }
    val cameraPermission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) scanLauncher.launch(Intent(context, CaptureActivity::class.java))
        else error = "Permiso de cámara necesario para leer el QR; puedes pegar el token manualmente."
    }

    fun execute(action: suspend () -> Unit) {
        scope.launch {
            loading = true
            error = null
            try { action() } catch (cause: Exception) {
                error = cause.message ?: "No se pudo completar la operación VXP"
            } finally { loading = false }
        }
    }

    suspend fun loadDataAsync() {
        val client = VxpClient(baseUrl, token)
        val loadedProducts = withContext(Dispatchers.IO) { client.listProducts() }
        val loadedSales = withContext(Dispatchers.IO) { client.listSales() }
        val loadedSummary = withContext(Dispatchers.IO) { client.getSummary() }
        products = loadedProducts
        sales = loadedSales
        summary = loadedSummary
        status = "Datos cargados desde ${baseUrl}"
    }

    fun loadData() = execute { loadDataAsync() }

    fun login() = execute {
        val client = VxpClient(baseUrl, "")
        val session = withContext(Dispatchers.IO) {
            if (client.needsSetup()) client.setup(username, password, deviceToken.ifBlank { null })
            else client.login(username, password, deviceToken.ifBlank { null })
        }
        token = session.token
        status = "Sesión de usuario ${session.user.username} (${session.user.role})"
        loadDataAsync()
    }

    fun pair() = execute {
        val credentials = withContext(Dispatchers.IO) {
            VxpClient(baseUrl, "").pair(pairingToken, deviceName, mode)
        }
        deviceToken = credentials.token
        status = "Conexión ${credentials.role} registrada; ahora inicia sesión con tu usuario."
    }

    fun startPrimary() = execute {
        val url = withContext(Dispatchers.IO) {
            VxpMobileBackendBridge.start(databasePath, "0.0.0.0:8787")
        }
        baseUrl = url.replace("0.0.0.0", "127.0.0.1")
        status = "Backend primario activo en $baseUrl. Comparte la IP LAN con los secundarios."
    }

    fun stopPrimary() = execute {
        withContext(Dispatchers.IO) { VxpMobileBackendBridge.stop() }
        status = "Backend primario detenido."
    }

    fun quickSale() = execute {
        val product = products.firstOrNull() ?: throw IllegalStateException("Carga primero un producto.")
        withContext(Dispatchers.IO) {
            VxpClient(baseUrl, token).createSale(
                listOf(SaleLineInput(product.id, 1, product.price_cents))
            )
        }
        status = "Venta registrada; el stock se actualizó en el backend."
        loadDataAsync()
    }

    Scaffold(
        modifier = Modifier.fillMaxSize(),
        topBar = {
            TopAppBar(
                title = { Text("VXP · Backend móvil") },
                colors = TopAppBarDefaults.topAppBarColors(
                    containerColor = MaterialTheme.colorScheme.surface,
                    titleContentColor = MaterialTheme.colorScheme.onSurface
                )
            )
        },
        contentWindowInsets = WindowInsets.safeDrawing
    ) { padding ->
        LazyColumn(
            modifier = Modifier.fillMaxSize().padding(padding),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            item {
                Text("Modo del dispositivo", style = MaterialTheme.typography.headlineSmall)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(onClick = { mode = "primary" }, enabled = mode != "primary") { Text("Primario") }
                    Button(onClick = { mode = "secondary" }, enabled = mode != "secondary") { Text("Secundario") }
                }
                Text(
                    if (mode == "primary") "Este teléfono mantiene SQLite autoritativo y la API LAN."
                    else "Este teléfono se conecta al backend del móvil primario.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
            if (mode == "primary") {
                item {
                    OutlinedTextField(
                        value = databasePath, onValueChange = { databasePath = it },
                        label = { Text("Base SQLite primaria") }, modifier = Modifier.fillMaxWidth(), singleLine = true
                    )
                }
                item {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(onClick = ::startPrimary, enabled = !loading) { Text("Iniciar backend") }
                        Button(onClick = ::stopPrimary, enabled = !loading) { Text("Detener") }
                    }
                }
            }
            item {
                OutlinedTextField(
                    value = baseUrl, onValueChange = { baseUrl = it },
                    label = { Text("URL del backend") }, modifier = Modifier.fillMaxWidth(), singleLine = true
                )
                Text("Emulador Android: 10.0.2.2. Teléfono físico: IP LAN del primario.", style = MaterialTheme.typography.bodySmall)
            }
            item {
                OutlinedTextField(value = pairingToken, onValueChange = { pairingToken = it }, label = { Text("Token QR de emparejamiento") }, modifier = Modifier.fillMaxWidth(), singleLine = true)
                OutlinedTextField(value = deviceName, onValueChange = { deviceName = it }, label = { Text("Nombre del dispositivo") }, modifier = Modifier.fillMaxWidth(), singleLine = true)
                Text("La función de conexión se toma del modo seleccionado arriba.", style = MaterialTheme.typography.bodySmall)
                Button(onClick = { cameraPermission.launch("android.permission.CAMERA") }, enabled = !loading, modifier = Modifier.fillMaxWidth()) { Text("Escanear QR") }
                Button(onClick = ::pair, enabled = !loading && pairingToken.isNotBlank() && deviceName.isNotBlank(), modifier = Modifier.fillMaxWidth()) { Text("Registrar conexión") }
            }
            item {
                OutlinedTextField(value = username, onValueChange = { username = it }, label = { Text("Usuario") }, modifier = Modifier.fillMaxWidth(), singleLine = true)
                OutlinedTextField(value = password, onValueChange = { password = it }, label = { Text("Contraseña") }, visualTransformation = PasswordVisualTransformation(), modifier = Modifier.fillMaxWidth(), singleLine = true)
                Button(onClick = ::login, enabled = !loading && username.isNotBlank() && password.length >= 12, modifier = Modifier.fillMaxWidth()) { Text("Entrar con usuario") }
                Text("El token de conexión se envía aparte; los permisos dependen del rol del usuario.", style = MaterialTheme.typography.bodySmall)
            }
            item {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(onClick = ::loadData, enabled = !loading && token.isNotBlank()) { Text("Cargar datos") }
                    Button(onClick = ::quickSale, enabled = !loading && products.isNotEmpty()) { Text("Venta básica") }
                }
                if (loading) CircularProgressIndicator(modifier = Modifier.size(22.dp))
            }
            error?.let { message -> item { Text(message, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall) } }
            item { Text(status, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant) }
            summary?.let { value ->
                item {
                    Text("Resumen: ${value.sales_today} ventas · ${value.products} productos · stock bajo ${value.low_stock}", style = MaterialTheme.typography.titleMedium)
                }
            }
            item { Text("Productos", style = MaterialTheme.typography.titleLarge) }
            if (products.isEmpty() && !loading) {
                item { Text("Aún no hay productos cargados.", color = MaterialTheme.colorScheme.onSurfaceVariant) }
            }
            items(products, key = { it.id }) { product ->
                Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface)) {
                    Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Text(product.name, style = MaterialTheme.typography.titleMedium)
                        Text(product.sku, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        Text("Disponibles: ${product.availableStock} · ${if (product.lowStock) "Stock bajo" else "Disponible"}")
                        Text("Precio USD ${product.price_cents / 100}.${"%02d".format((product.price_cents % 100).toInt())}")
                    }
                }
            }
            item { Text("Ventas cargadas: ${sales.size}", style = MaterialTheme.typography.bodySmall) }
        }
    }
}
