.PHONY: web-install web-dev web-build web-check web-test api-check rust-check rust-test rust-fmt rust-clippy check demo docker-web-check docker-rust-check docker-e2e docker-check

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
	cargo fmt --all -- --check

rust-clippy:
	cargo clippy --workspace --all-targets --locked -- -D warnings

check: web-check api-check rust-fmt rust-check rust-test rust-clippy

demo:
	node scripts/dev-api.mjs &
	npm --prefix apps/web run dev -- --host 0.0.0.0

docker-web-check:
	docker compose --profile test run --rm test-web

docker-rust-check:
	docker compose --profile test run --rm test-rust

docker-e2e:
	docker compose --profile test run --rm test-e2e

docker-check: docker-web-check docker-rust-check
