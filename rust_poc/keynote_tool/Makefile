.DEFAULT_GOAL := help

CARGO ?= cargo
INPUT ?= ../../GRADIENT.key
ARGS ?=

.PHONY: help build compile test parse

help: ## Show available targets
	@echo "Usage: make <target> [INPUT=/path/to/file.key] [ARGS='...']"
	@echo ""
	@awk 'BEGIN {FS=":.*## "}; /^[a-zA-Z0-9_.-]+:.*## / {printf "  %-8s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

build: ## Build debug binary
	$(CARGO) build

compile: ## Build release binary
	$(CARGO) build --release

test: ## Run test suite
	$(CARGO) test

parse: ## Inspect Keynote input (.key/.iwa/dir)
	@if [ ! -e "$(INPUT)" ]; then \
		echo "Input not found: $(INPUT)"; \
		echo "Try: make parse INPUT=/path/to/file.key"; \
		exit 1; \
	fi
	$(CARGO) run -- pkg inspect "$(INPUT)" $(ARGS)
