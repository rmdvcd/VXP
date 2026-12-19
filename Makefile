.PHONY: web-install web-dev web-build web-check web-test api-check rust-check rust-test mobile-bindings mobile-android mobile-ios mobile-ios-test check demo

web-install:
	npm --prefix apps/web install

web-dev:
	npm --prefix apps/web run dev

web-build:
	npm --prefix apps/web run build

web-check:
	npm --prefix apps/web run check
	npm --prefix apps/web run test:coverage

web-test:
	npm --prefix apps/web run test:e2e

api-check:
	node scripts/check-api-contract.mjs

rust-check:
	cargo check --workspace

rust-test:
	cargo test --workspace

mobile-bindings:
	bash scripts/build-mobile-rust.sh

mobile-android: mobile-bindings
	cargo ndk -t arm64-v8a -t x86_64 build -p vxp-mobile-backend --release
	mkdir -p apps/android/app/src/main/jniLibs/arm64-v8a apps/android/app/src/main/jniLibs/x86_64
	cp target/aarch64-linux-android/release/libvxp_mobile_backend.so apps/android/app/src/main/jniLibs/arm64-v8a/
	cp target/x86_64-linux-android/release/libvxp_mobile_backend.so apps/android/app/src/main/jniLibs/x86_64/
	cd apps/android && ./gradlew testDebugUnitTest assembleDebug

mobile-ios: mobile-bindings
	cargo build -p vxp-mobile-backend --release --target aarch64-apple-ios-sim
	mkdir -p apps/ios/Rust
	cp target/aarch64-apple-ios-sim/release/libvxp_mobile_backend.a apps/ios/Rust/
	cd apps/ios && xcodegen generate
	cd apps/ios && xcodebuild -project Vxp.xcodeproj -scheme Vxp -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' CODE_SIGNING_ALLOWED=NO build

mobile-ios-test: mobile-ios
	@UDID="$$(xcrun simctl list devices available | grep -oE '[A-F0-9]{8}-[A-F0-9]{4}-[A-F0-9]{4}-[A-F0-9]{4}-[A-F0-9]{12}' | head -1)"; \
	test -n "$$UDID" && cd apps/ios && \
	xcodebuild test -project Vxp.xcodeproj -scheme Vxp -destination "platform=iOS Simulator,id=$$UDID" CODE_SIGNING_ALLOWED=NO

check: web-check api-check rust-check rust-test

demo:
	node scripts/dev-api.mjs &
	npm --prefix apps/web run dev -- --host 0.0.0.0
