#!/usr/bin/env bash
# Prints the newest Dylint release that crates.io published for every crate in
# CRATES before the cutoff, so `make update-deps` moves the two library pins in
# Cargo.toml and the two tools CI installs to one release at least
# MIN_AGE_DAYS old. cargo upgrade picks the newest release whatever its age, so
# the recipe hands it this one instead.
#
# Usage: scripts/dylint-release.sh <cutoff>
#   cutoff is a UTC time as YYYY-MM-DDTHH:MM:SSZ.
#
# A release published at or after the cutoff is skipped for the newest one
# before it, and a release crates.io gives no publish time for is held. Both are
# logged to stderr. Yanked and pre-release versions never qualify. stdout is
# the version and nothing else.
set -Eeuo pipefail

trap 'echo "E: dylint-release failed on line $LINENO" >&2' ERR

readonly CRATES=(dylint_linting dylint_testing cargo-dylint dylint-link)
readonly RELEASE_TIME='^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$'

# The filter reads one versions response per crate and prints `log <text>` for
# each release it passes over, then `pick <version>` when one qualifies.
# shellcheck disable=SC2016 # jq expands $cutoff and $form, not the shell
readonly FILTER='
	def published: .created_at // "" | sub("\\.[0-9]+Z$"; "Z");
	def numbers: split(".") | map(tonumber);
	[.[] | [.versions[] | select((.yanked | not) and (.num | test("^[0-9]+\\.[0-9]+\\.[0-9]+$")))
		| {crate, num, at: published}]] as $crates
	| ($crates | flatten) as $all
	| ($all[] | select(.at | test($form) | not) | "log held \(.crate) \(.num): crates.io gives no publish time"),
	  ($all[] | select((.at | test($form)) and .at >= $cutoff) | "log skipped \(.crate) \(.num): published \(.at), after the cutoff \($cutoff)"),
	  ($crates | map([.[] | select((.at | test($form)) and .at < $cutoff) | .num])
		| reduce .[1:][] as $aged (.[0]; map(select(. as $num | $aged | index($num))))
		| max_by(numbers) | select(. != null) | "pick \(.)")'

info() { echo "I: $*" >&2; }

die() {
	echo "E: $*" >&2
	exit 1
}

# fetch_versions prints crates.io's versions response for each crate in CRATES.
# Returns curl's status.
fetch_versions() {
	local crate
	for crate in "${CRATES[@]}"; do
		curl -fsS -A 'update-deps (min-age check)' "https://crates.io/api/v1/crates/${crate}/versions?per_page=100"
	done
}

# main prints the version every crate in CRATES published before the cutoff in
# $1. Returns 0, or dies when the cutoff is malformed or no release qualifies.
main() {
	[[ $# -eq 1 && "$1" =~ $RELEASE_TIME ]] || die "usage: $0 <cutoff as YYYY-MM-DDTHH:MM:SSZ>"
	local cutoff="$1" verdicts kind text version=""

	verdicts="$(fetch_versions | jq -rs --arg cutoff "$cutoff" --arg form "$RELEASE_TIME" "$FILTER")"

	while read -r kind text; do
		case "$kind" in
		log) info "$text" ;;
		pick) version="$text" ;;
		esac
	done <<<"$verdicts"

	[[ -n "$version" ]] || die "no Dylint release was published for ${CRATES[*]} before $cutoff"
	echo "$version"
}

main "$@"
