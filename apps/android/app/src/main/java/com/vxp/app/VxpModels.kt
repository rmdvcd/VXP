package com.vxp.app

data class Product(
    val id: String,
    val sku: String,
    val name: String,
    val category: String?,
    val price_cents: Long,
    val stock_on_hand: Long,
    val stock_reserved: Long,
    val low_stock_threshold: Long,
    val active: Boolean,
    val revision: Long,
    val updated_at: String
) {
    val availableStock: Long
        get() = VxpCoreBridge.availableStock(stock_on_hand, stock_reserved)

    val lowStock: Boolean
        get() = VxpCoreBridge.isLowStock(stock_on_hand, stock_reserved, low_stock_threshold)
}

data class User(val id: String, val username: String, val role: String)
data class AuthSession(val token: String, val user: User)
data class DeviceCredentials(val id: String, val name: String, val role: String, val token: String)
data class SaleLineInput(val product_id: String, val quantity: Long, val unit_price_cents: Long)
data class SaleLine(
    val id: String,
    val product_id: String,
    val quantity: Long,
    val unit_price_cents: Long,
    val line_total_cents: Long
)
data class Sale(
    val id: String,
    val lines: List<SaleLine>,
    val total_cents: Long,
    val revision: Long,
    val created_at: String
)
data class Summary(
    val products: Long,
    val low_stock: Long,
    val sales_today: Long,
    val revenue_today_cents: Long,
    val inventory_value_cents: Long
)
