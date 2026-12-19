import XCTest
@testable import Vxp

final class VxpCoreTests: XCTestCase {
    func testAvailableStockUsesReservedUnits() {
        XCTAssertEqual(VxpCoreBridge.availableStock(onHand: 10, reserved: 3), 7)
    }

    func testLowStockIncludesThreshold() {
        XCTAssertTrue(VxpCoreBridge.isLowStock(onHand: 5, reserved: 3, threshold: 2))
        XCTAssertFalse(VxpCoreBridge.isLowStock(onHand: 8, reserved: 0, threshold: 5))
    }

    func testSkuNormalizationRemainsShared() {
        XCTAssertEqual(VxpCoreBridge.normalizeSku(" ab-001 "), "AB-001")
    }
}
