.PHONY: setup dev demo demo-reset backend frontend quickcheck check format hooks browser-install browser-build browser-test browser-debug

PLAYWRIGHT_ARGS ?=

setup:
	pnpm --dir frontend install --frozen-lockfile

dev:
	./scripts/dev.sh

demo:
	pnpm --dir frontend build
	cargo run --locked --example demo

demo-reset:
	cargo run --locked --example demo -- reset

backend:
	COINZ_ORIGIN=http://localhost:5173 cargo run -- serve

frontend:
	pnpm --dir frontend dev

quickcheck:
	node scripts/version.mjs
	cargo fmt --all --check
	pnpm --dir frontend format:check
	pnpm --dir frontend lint

check: quickcheck
	node --test scripts/release.test.mjs
	bash scripts/ci-image-push.test.sh
	cargo clippy --workspace --all-targets --locked -- -D warnings
	cargo test --workspace --locked
	cargo test --locked --example demo
	pnpm --dir frontend check
	pnpm --dir frontend test
	pnpm --dir frontend build
	cargo build --release --locked
	pnpm --dir frontend test:e2e

format:
	cargo fmt --all
	pnpm --dir frontend format

hooks:
	git rev-parse --git-dir >/dev/null
	git config core.hooksPath .githooks
	@echo 'Installed coinz pre-commit checks.'

browser-install:
	pnpm --dir frontend exec playwright install chromium

browser-build:
	pnpm --dir frontend build
	cargo build --release --locked

browser-test: browser-build
	pnpm --dir frontend exec playwright test $(PLAYWRIGHT_ARGS)

browser-debug: browser-build
	pnpm --dir frontend exec playwright test --debug $(PLAYWRIGHT_ARGS)
