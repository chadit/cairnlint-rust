.PHONY: update-deps

# A hijacked release is usually found and pulled within days, so nothing younger than this many days enters the tree.
MIN_AGE_DAYS := 3

# pinact runs from this exact release, because go run with @latest fetches the newest one whatever
# its age. update-deps moves it to the newest release at least MIN_AGE_DAYS old after it runs, so the
# move takes effect on the next run. The go run path names the major version, so it comes from the
# pin, and a move to a new major changes the path with it.
PINACT_VERSION := v5.0.2

# The cutoff is the start of the run less MIN_AGE_DAYS, in UTC. BSD date reads an epoch with -r and GNU
# date with -d @; GNU date takes -r as a file to read, so that error is dropped before the fallback runs.
update-deps: CUTOFF := $(shell start=$$(date -u +%s) && cutoff=$$((start - $(MIN_AGE_DAYS) * 86400)) && { date -u -r "$$cutoff" +%Y-%m-%dT%H:%M:%SZ 2>/dev/null || date -u -d "@$$cutoff" +%Y-%m-%dT%H:%M:%SZ; })

# The nightly and clippy_utils rev move first so the Dylint pins resolve against the new nightly.
# cargo dylint upgrade and cargo upgrade both take the newest release whatever its age, so
# scripts/clippy-upgrade.sh steps cargo dylint upgrade back past any rev committed after the cutoff,
# and scripts/dylint-release.sh names the newest Dylint release crates.io published before it for
# the two library crates and the two tools CI installs, whose pins in ci.yml move with them. sed takes
# the -i.bak form because BSD and GNU sed both read it.
# cargo and pinact take only an age and count it from their own clock, so their cutoff lands the
# few minutes the earlier steps took after this one. The cargo setting makes the resolver skip a
# version younger than MIN_AGE_DAYS for the newest one before it, in cargo upgrade and cargo update.
# pinact runs as a one-shot so nothing is installed; the token keeps it under the API rate limit,
# and --min-age makes it skip action releases younger than MIN_AGE_DAYS. From v5 on, --min-age also
# checks the age of every action pin already in the workflows.
update-deps: export CARGO_REGISTRY_GLOBAL_MIN_PUBLISH_AGE := $(MIN_AGE_DAYS) days
update-deps: ## Move the nightly and clippy_utils rev, the Dylint pins in Cargo.toml and ci.yml, Cargo.lock, the action pins and PINACT_VERSION to the newest release at least MIN_AGE_DAYS old
	scripts/clippy-upgrade.sh $(CUTOFF)
	version="$$(scripts/dylint-release.sh $(CUTOFF))" && cargo upgrade --pinned --incompatible -p "dylint_linting@=$$version" -p "dylint_testing@=$$version" && \
	  sed -i.bak -E "s/(cargo-dylint|dylint-link)@[0-9.]+/\1@$$version/g" .github/workflows/ci.yml && rm -f .github/workflows/ci.yml.bak
	cargo update
	GITHUB_TOKEN="$$(gh auth token)" go run github.com/suzuki-shunsuke/pinact/$(firstword $(subst ., ,$(PINACT_VERSION)))/cmd/pinact@$(PINACT_VERSION) run --update --min-age $(MIN_AGE_DAYS)
	scripts/pinact-release.sh $(CUTOFF)

.PHONY: test eval clean

# compiletest writes its build files under TMPDIR with fixed names, so cargo
# test runs with a private TMPDIR that the trap removes, pass or fail. A direct
# cargo test keeps them, which is how a .stderr file gets re-recorded.
test: ## Run cargo test in a private TMPDIR it then removes, then the eval, as CI does
	tmpdir=$$(mktemp -d) && trap 'rm -rf "$$tmpdir"' EXIT && TMPDIR="$$tmpdir" cargo test
	$(MAKE) --no-print-directory eval

# The eval's tests are ignored by plain cargo test because they need an
# installed cargo-dylint, which a plain cargo test cannot assume.
eval: ## Check the testdata/eval/ fixture crate through the installed cargo dylint and compare against its markers
	cargo test --test eval -- --ignored

# The eval fixture is its own workspace, so cargo clean at the root leaves its target/ behind.
clean: ## Remove target/ and the eval fixture's testdata/eval/target/
	cargo clean
	cargo clean --manifest-path testdata/eval/Cargo.toml
