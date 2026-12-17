#!/usr/bin/env bash
# Moves the clippy_utils rev in Cargo.toml and the nightly in rust-toolchain.toml
# of the package in the current directory to the newest clippy_utils version
# whose rev was committed before the cutoff. `cargo dylint upgrade` takes the
# newest version whatever its age, so a rev committed at or after the cutoff is
# skipped, and the upgrade runs again with --rust-version for the version
# before it. The rev's commit names a nightly that was already published, so a
# rev older than the cutoff brings an older nightly with it.
#
# Usage: scripts/clippy-upgrade.sh <cutoff>
#   cutoff is a UTC time as YYYY-MM-DDTHH:MM:SSZ.
#
# A rev GitHub gives no commit time for is held: both files go back to what
# they were, it is logged, and the script exits 0. A failed GitHub request or
# upgrade restores both files too, then exits non-zero. Progress goes to stderr.
set -Eeuo pipefail

trap 'echo "E: clippy-upgrade failed on line $LINENO" >&2' ERR

readonly CLIPPY_REPO="rust-lang/rust-clippy"
readonly PINNED_FILES=(Cargo.toml rust-toolchain.toml)
readonly RELEASE_TIME='^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$'

BACKUP_DIR=""
# KEEP_UPGRADE turns true once the written rev passes the cutoff, so every
# other way out of the script puts the pinned files back.
KEEP_UPGRADE=false

info() { echo "I: $*" >&2; }

die() {
	echo "E: $*" >&2
	exit 1
}

# restore copies the pinned files back from BACKUP_DIR. Returns cp's status.
restore() {
	local file
	for file in "${PINNED_FILES[@]}"; do
		cp -- "${BACKUP_DIR}/${file}" "$file"
	done
}

# cleanup restores the pinned files unless the upgrade was kept, then removes
# BACKUP_DIR. Returns rm's status.
cleanup() {
	if [[ -n "$BACKUP_DIR" ]]; then
		[[ "$KEEP_UPGRADE" == true ]] || restore
		rm -rf -- "$BACKUP_DIR"
	fi
}

# pinned_rev prints the clippy_utils rev Cargo.toml names. Returns sed's status.
pinned_rev() {
	sed -n 's/^clippy_utils = .*rev = "\([0-9a-f]\{40\}\)".*/\1/p' Cargo.toml
}

# pinned_channel prints the toolchain channel rust-toolchain.toml names.
# Returns sed's status.
pinned_channel() {
	sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml
}

# minor_before prints N-1 for the clippy_utils 0.1.N that the rev in $1 ships,
# the Rust minor version to hand --rust-version. Returns 0 or dies.
minor_before() {
	local rev="$1" minor
	minor="$(gh api "repos/${CLIPPY_REPO}/contents/clippy_utils/Cargo.toml?ref=${rev}" -H 'Accept: application/vnd.github.raw' |
		sed -n 's/^version = "0\.1\.\([0-9][0-9]*\)"$/\1/p')"
	[[ "$minor" =~ ^[0-9]+$ ]] || die "could not read the clippy_utils version at ${rev}"
	echo "$((minor - 1))"
}

# main runs the upgrade until it writes a rev committed before the cutoff in
# $1, or the rev the package already had. Returns 0 or dies.
main() {
	[[ $# -eq 1 && "$1" =~ $RELEASE_TIME ]] || die "usage: $0 <cutoff as YYYY-MM-DDTHH:MM:SSZ>"
	local cutoff="$1" before rev committed previous file
	local upgrade_args=()

	BACKUP_DIR="$(mktemp -d)"
	trap cleanup EXIT
	for file in "${PINNED_FILES[@]}"; do
		cp -- "$file" "${BACKUP_DIR}/${file}"
	done
	before="$(pinned_rev)"

	while true; do
		cargo dylint upgrade "${upgrade_args[@]}"
		rev="$(pinned_rev)"
		if [[ "$rev" == "$before" ]]; then
			info "clippy_utils stays at ${rev} on $(pinned_channel)"
			KEEP_UPGRADE=true
			return
		fi

		committed="$(gh api "repos/${CLIPPY_REPO}/commits/${rev}" --jq '.commit.committer.date')"
		if [[ ! "$committed" =~ $RELEASE_TIME ]]; then
			info "held clippy_utils at ${before}: GitHub gives ${rev} no commit time"
			return
		fi
		if [[ "$committed" < "$cutoff" ]]; then
			info "clippy_utils ${before} -> ${rev} on $(pinned_channel), committed ${committed}"
			KEEP_UPGRADE=true
			return
		fi

		info "skipped clippy_utils ${rev} on $(pinned_channel): committed ${committed}, after the cutoff ${cutoff}"
		previous="$(minor_before "$rev")"
		upgrade_args=(--rust-version "1.${previous}.0")
		restore
	done
}

main "$@"
