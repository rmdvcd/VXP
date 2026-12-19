package com.vxp.app

import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException

class VxpClient(private val baseUrl: String, private val token: String) {
    private val http = OkHttpClient()

    fun listProducts(): List<Product> {
        val array = JSONArray(request("/api/products"))
        return List(array.length()) { index -> parseProduct(array.getJSONObject(index)) }
    }

    fun listSales(): List<Sale> {
        val array = JSONArray(request("/api/sales"))
        return List(array.length()) { index -> parseSale(array.getJSONObject(index)) }
    }

    fun getSummary(): Summary {
        val value = JSONObject(request("/api/reports/summary"))
        return Summary(
            products = value.getLong("products"),
            low_stock = value.getLong("low_stock"),
            sales_today = value.getLong("sales_today"),
            revenue_today_cents = value.getLong("revenue_today_cents"),
            inventory_value_cents = value.getLong("inventory_value_cents")
        )
    }

    fun needsSetup(): Boolean = JSONObject(request("/api/auth/status", authenticated = false)).getBoolean("needs_setup")

    fun login(username: String, password: String, deviceToken: String? = null): AuthSession {
        val payload = JSONObject().put("username", username).put("password", password)
        if (deviceToken != null) payload.put("device_token", deviceToken)
        return parseAuth(JSONObject(request("/api/auth/login", "POST", payload, authenticated = false)))
    }

    fun setup(username: String, password: String, deviceToken: String? = null): AuthSession {
        val payload = JSONObject().put("username", username).put("password", password)
        if (deviceToken != null) payload.put("device_token", deviceToken)
        return parseAuth(JSONObject(request("/api/auth/setup", "POST", payload, authenticated = false)))
    }

    fun pair(token: String, name: String, role: String): DeviceCredentials {
        val payload = JSONObject().put("token", token).put("name", name).put("role", role)
        val value = JSONObject(request("/api/pairing/complete", "POST", payload, authenticated = false))
        return DeviceCredentials(
            id = value.getString("id"), name = value.getString("name"),
            role = value.getString("role"), token = value.getString("token")
        )
    }

    fun createSale(lines: List<SaleLineInput>): Sale {
        val array = JSONArray()
        for (line in lines) {
            array.put(JSONObject()
                .put("product_id", line.product_id)
                .put("quantity", line.quantity)
                .put("unit_price_cents", line.unit_price_cents))
        }
        val payload = JSONObject().put("lines", array)
        return parseSale(JSONObject(request("/api/sales", "POST", payload)))
    }

    private fun parseAuth(value: JSONObject): AuthSession {
        val user = value.getJSONObject("user")
        return AuthSession(
            token = value.getString("token"),
            user = User(user.getString("id"), user.getString("username"), user.getString("role"))
        )
    }

    private fun parseProduct(value: JSONObject) = Product(
        id = value.getString("id"), sku = value.getString("sku"), name = value.getString("name"),
        category = if (value.isNull("category")) null else value.getString("category"),
        price_cents = value.getLong("price_cents"), stock_on_hand = value.getLong("stock_on_hand"),
        stock_reserved = value.getLong("stock_reserved"), low_stock_threshold = value.getLong("low_stock_threshold"),
        active = value.getBoolean("active"), revision = value.getLong("revision"), updated_at = value.getString("updated_at")
    )

    private fun parseSale(value: JSONObject): Sale {
        val array = value.getJSONArray("lines")
        val lines = List(array.length()) { index ->
            val line = array.getJSONObject(index)
            SaleLine(
                id = line.getString("id"), product_id = line.getString("product_id"),
                quantity = line.getLong("quantity"), unit_price_cents = line.getLong("unit_price_cents"),
                line_total_cents = line.getLong("line_total_cents")
            )
        }
        return Sale(
            id = value.getString("id"), lines = lines, total_cents = value.getLong("total_cents"),
            revision = value.getLong("revision"), created_at = value.getString("created_at")
        )
    }

    private fun request(
        path: String,
        method: String = "GET",
        payload: JSONObject? = null,
        authenticated: Boolean = true
    ): String {
        val body = payload?.toString()?.toRequestBody("application/json; charset=utf-8".toMediaType())
        val builder = Request.Builder()
            .url(baseUrl.trimEnd('/') + path)
            .header("Accept", "application/json")
            .method(method, body)
        if (authenticated && token.isNotEmpty()) builder.header("Authorization", "Bearer $token")
        return http.newCall(builder.build()).execute().use { response ->
            val responseBody = response.body?.string().orEmpty()
            if (!response.isSuccessful) throw IOException("VXP respondió ${response.code}: $responseBody")
            responseBody
        }
    }
}
