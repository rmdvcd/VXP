import Foundation

struct Product: Codable, Identifiable, Sendable {
    let id: String
    let sku: String
    let name: String
    let category: String?
    let price_cents: Int64
    let stock_on_hand: Int64
    let stock_reserved: Int64
    let low_stock_threshold: Int64
    let active: Bool
    let revision: Int64
    let updated_at: String

    var availableStock: Int64 {
        VxpCoreBridge.availableStock(onHand: stock_on_hand, reserved: stock_reserved)
    }

    var lowStock: Bool {
        VxpCoreBridge.isLowStock(
            onHand: stock_on_hand,
            reserved: stock_reserved,
            threshold: low_stock_threshold
        )
    }
}

struct User: Codable, Sendable {
    let id: String
    let username: String
    let role: String
}

struct AuthSession: Codable, Sendable {
    let token: String
    let user: User
}

struct DeviceCredentials: Codable, Sendable {
    let id: String
    let name: String
    let role: String
    let token: String
}

struct SaleLineInput: Codable, Sendable {
    let product_id: String
    let quantity: Int64
    let unit_price_cents: Int64
}

struct SaleLine: Codable, Sendable {
    let id: String
    let product_id: String
    let quantity: Int64
    let unit_price_cents: Int64
    let line_total_cents: Int64
}

struct Sale: Codable, Sendable {
    let id: String
    let lines: [SaleLine]
    let total_cents: Int64
    let revision: Int64
    let created_at: String
}

struct Summary: Codable, Sendable {
    let products: Int64
    let low_stock: Int64
    let sales_today: Int64
    let revenue_today_cents: Int64
    let inventory_value_cents: Int64
}
