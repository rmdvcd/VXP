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
