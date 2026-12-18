.PHONY: web-install web-dev web-build web-check web-test api-check rust-check rust-test mobile-bindings check demo

web-install:
	npm --prefix apps/web install

web-dev:
	npm --prefix apps/web run dev

web-build:
	npm --prefix apps/web run build

web-check:
	npm --prefix apps/web run check
	npm --prefix apps/web run test:coverage

api-check:
	node scripts/check-api-contract.mjs

rust-check:
	cargo check --workspace

rust-test:
	cargo test --workspace

mobile-bindings:
	./scripts/build-mobile-rust.sh

check: web-check api-check rust-check rust-test

demo:
	node scripts/dev-api.mjs &
	npm --prefix apps/web run dev -- --host 0.0.0.0
