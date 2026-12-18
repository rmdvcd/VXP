package com.vxp.app

import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException

class VxpClient(
    private val baseUrl: String,
    private val token: String
) {
    private val http = OkHttpClient()

    fun listProducts(): List<Product> {
        val array = JSONArray(request("/api/products"))
        return List(array.length()) { index -> parseProduct(array.getJSONObject(index)) }
    }

    private fun request(path: String): String {
        val request = Request.Builder()
            .url(baseUrl.trimEnd('/') + path)
            .header("Authorization", "Bearer $token")
            .header("Accept", "application/json")
            .get()
            .build()
        return http.newCall(request).execute().use { response ->
            val body = response.body?.string().orEmpty()
            if (!response.isSuccessful) throw IOException("VXP respondió ${response.code}: $body")
            body
        }
    }

    private fun parseProduct(value: JSONObject) = Product(
        id = value.getString("id"),
        sku = value.getString("sku"),
        name = value.getString("name"),
        category = if (value.isNull("category")) null else value.getString("category"),
        price_cents = value.getLong("price_cents"),
        stock_on_hand = value.getLong("stock_on_hand"),
        stock_reserved = value.getLong("stock_reserved"),
        low_stock_threshold = value.getLong("low_stock_threshold"),
        active = value.getBoolean("active"),
        revision = value.getLong("revision"),
        updated_at = value.getString("updated_at")
    )
}
