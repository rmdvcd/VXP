import Foundation
import VxpCore

enum VxpCoreBridge {
    static func availableStock(onHand: Int64, reserved: Int64) -> Int64 {
        availableStockFfi(onHand: onHand, reserved: reserved)
    }

    static func isLowStock(onHand: Int64, reserved: Int64, threshold: Int64) -> Bool {
        isLowStockFfi(onHand: onHand, reserved: reserved, threshold: threshold)
    }

    static func normalizeSku(_ value: String) -> String {
        normalizeSkuFfi(value)
    }
}
