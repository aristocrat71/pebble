# Common tasks. Run `make` for the list.

.PHONY: help dev check test fmt build speech-model logs

help:
	@echo "make dev             run Pebble"
	@echo "make check           format check, build, tests and the frontend check"
	@echo "make test            Rust unit tests"
	@echo "make fmt             format the Rust code"
	@echo "make build           build the app bundle"
	@echo "make speech-model    download the speech model"
	@echo "make logs            follow Pebble's app log"

dev:
	bun run tauri dev

check:
	./scripts/check.sh

test:
	cargo test -q --workspace

fmt:
	cargo fmt --all

build:
	bun run tauri build

speech-model:
	./scripts/fetch-speech-model.sh

logs:
	tail -f ~/Library/Logs/Pebble/pebble.log
