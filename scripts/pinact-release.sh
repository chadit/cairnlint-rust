#!/usr/bin/env bash
# Moves PINACT_VERSION in the Makefile in the current directory to the newest
# pinact release GitHub published before the cutoff, so the next
# `make update-deps` runs a pinact at least MIN_AGE_DAYS old. go run with
# @latest would fetch the newest release whatever its age.
#
# Usage: scripts/pinact-release.sh <cutoff>
#   cutoff is a UTC time as YYYY-MM-DDTHH:MM:SSZ.
#
# A release in a newer major qualifies too, since the Makefile takes the major
# in the go run path from the pin. Drafts and pre-releases never qualify. A
# newer release published at or after the cutoff is skipped for the newest one
# before it, and one GitHub gives no publish time for is held. Both are logged.
# When none qualifies the pin stays and stderr says so. The pin never moves backwards. A failed GitHub request
# exits non-zero with the Makefile untouched.
set -Eeuo pipefail

trap 'echo "E: pinact-release failed on line $LINENO" >&2' ERR

readonly PINACT_REPO="suzuki-shunsuke/pinact"
readonly MAKEFILE="Makefile"
readonly RELEASE_TIME='^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$'
readonly TAG='^v[0-9]+\.[0-9]+\.[0-9]+$'

# The filter reads GitHub's releases list and prints `log <text>` for each
# newer release it passes over, then `pick <tag> <published>` when one
# qualifies.
# shellcheck disable=SC2016 # jq expands $current, $cutoff, $form and $tag, not the shell
readonly FILTER='
	def numbers: ltrimstr("v") | split(".") | map(tonumber);
	def published: .published_at // "" | sub("\\.[0-9]+Z$"; "Z");
	[.[] | select((.draft | not) and (.prerelease | not) and (.tag_name | test($tag)))
		| select((.tag_name | numbers) > ($current | numbers))]
	| (.[] | select(published | test($form) | not) | "log held pinact \(.tag_name): GitHub gives it no publish time"),
	  (.[] | select((published | test($form)) and published >= $cutoff)
		| "log skipped pinact \(.tag_name): published \(published), after the cutoff \($cutoff)"),
	  ([.[] | select((published | test($form)) and published < $cutoff)] | max_by(.tag_name | numbers)
		| select(. != null) | "pick \(.tag_name) \(published)")'

info() { echo "I: $*" >&2; }

die() {
	echo "E: $*" >&2
	exit 1
}

# main moves the pin for the cutoff in $1. Returns 0 or dies.
main() {
	[[ $# -eq 1 && "$1" =~ $RELEASE_TIME ]] || die "usage: $0 <cutoff as YYYY-MM-DDTHH:MM:SSZ>"
	local cutoff="$1" current releases verdicts kind text next="" published=""

	current="$(sed -n 's/^PINACT_VERSION := \(.*\)$/\1/p' "$MAKEFILE")"
	[[ "$current" =~ $TAG ]] || die "${MAKEFILE} has no PINACT_VERSION line naming a vX.Y.Z release"

	releases="$(gh api "repos/${PINACT_REPO}/releases?per_page=100")"
	verdicts="$(jq -r --arg current "$current" --arg cutoff "$cutoff" --arg form "$RELEASE_TIME" --arg tag "$TAG" \
		"$FILTER" <<<"$releases")"

	while read -r kind text; do
		case "$kind" in
		log) info "$text" ;;
		pick) read -r next published <<<"$text" ;;
		esac
	done <<<"$verdicts"

	if [[ -z "$next" ]]; then
		info "pinact stays at ${current}: no newer release was published before ${cutoff}"
		return
	fi

	sed -i.bak "s/^PINACT_VERSION := ${current}$/PINACT_VERSION := ${next}/" "$MAKEFILE"
	rm -f -- "${MAKEFILE}.bak"
	grep -qx "PINACT_VERSION := ${next}" "$MAKEFILE" || die "the PINACT_VERSION line in ${MAKEFILE} did not move to ${next}"
	info "pinact ${current} -> ${next}, published ${published}"
}

main "$@"
