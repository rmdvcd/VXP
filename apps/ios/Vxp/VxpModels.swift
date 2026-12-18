import Foundation

struct Product: Codable, Identifiable {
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
