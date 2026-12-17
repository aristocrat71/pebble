# Common tasks. Run `make` for the list.
# `make dev logger=1` also opens the debug trail at the top left of the screen.

ifeq ($(logger),1)
APP_ARGS := -- -- logger=1
endif

.PHONY: help dev check test fmt eval build speech-model logs

help:
	@echo "make dev [logger=1]  run Pebble; logger=1 shows the debug trail"
	@echo "make check           format check, build, tests and the frontend check"
	@echo "make test            Rust unit tests"
	@echo "make fmt             format the Rust code"
	@echo "make eval [only=ID] [model=NAME] [dialect=tools] [open_model=NAME]  run the eval cases"
	@echo "make build           build the app bundle"
	@echo "make speech-model    download the speech model"
	@echo "make logs            follow Pebble's app log"

dev:
	bun run tauri dev $(APP_ARGS)

check:
	./scripts/check.sh

test:
	cargo test -q --workspace

fmt:
	cargo fmt --all

eval:
	cargo run -q -p pebble-eval -- run $(if $(only),--only $(only)) $(if $(model),--model $(model)) $(if $(dialect),--dialect $(dialect)) $(if $(open_model),--open-model $(open_model))

build:
	bun run tauri build

speech-model:
	./scripts/fetch-speech-model.sh

logs:
	tail -f ~/Library/Logs/Pebble/pebble.log
