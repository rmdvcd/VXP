.PHONY: web-install web-dev web-build web-check web-test api-check rust-check rust-test rust-fmt rust-clippy check demo

web-install:
	npm --prefix apps/web ci --no-audit --no-fund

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
	cargo check --workspace --locked

rust-test:
	cargo test --workspace --locked

rust-fmt:
	cargo fmt -p vxp-server -p vxp-desktop -- --check

rust-clippy:
	cargo clippy --workspace --all-targets --locked -- -D warnings

check: web-check api-check rust-fmt rust-check rust-test rust-clippy

demo:
	node scripts/dev-api.mjs &
	npm --prefix apps/web run dev -- --host 0.0.0.0
