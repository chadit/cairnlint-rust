//! Drives the three scripts `make update-deps` runs to keep every pin it moves
//! at least three days old. Each test puts stand-ins for the outside programs
//! the scripts call, `curl`, `cargo`, and `gh`, first on `PATH`, and checks
//! what the scripts print and the pinned files they leave behind.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const DYLINT_RELEASE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/dylint-release.sh");
const CLIPPY_UPGRADE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/clippy-upgrade.sh");
const PINACT_RELEASE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/pinact-release.sh");

/// Answers each request with the response file named for the crate in its URL,
/// `.../crates/<crate>/versions?...`, the way crates.io's versions API does.
const STAND_IN_CURL: &str = r#"#!/usr/bin/env bash
set -euo pipefail
url="${*: -1}"
crate="${url#*/crates/}"
cat "$(dirname "$0")/${crate%%/*}.json"
"#;

/// Plays `cargo dylint upgrade [--rust-version 1.N.0]` from the `revs` file,
/// whose lines are `<minor> <rev> <channel>`, newest first: it writes the
/// newest line's rev and channel, or the line for minor N.
const STAND_IN_CARGO: &str = r#"#!/usr/bin/env bash
set -euo pipefail
revs="$(dirname "$0")/revs"
if [[ "${3:-}" == --rust-version ]]; then
	minor="${4#1.}"
	read -r _ rev channel < <(awk -v minor="${minor%.0}" '$1 == minor' "$revs")
else
	read -r _ rev channel < "$revs"
fi
sed -i.bak "s/rev = \"[0-9a-f]*\"/rev = \"${rev}\"/" Cargo.toml
sed -i.bak "s/^channel = .*/channel = \"${channel}\"/" rust-toolchain.toml
rm -f Cargo.toml.bak rust-toolchain.toml.bak
"#;

/// Plays GitHub: a clippy rev's commit time comes from the `dates` file,
/// `<rev> <time>` per line, its clippy_utils manifest from the `revs` file,
/// and pinact's releases from the `releases.json` file. A `gh-fails` file
/// makes every request fail.
const STAND_IN_GH: &str = r#"#!/usr/bin/env bash
set -euo pipefail
dir="$(dirname "$0")"
[[ ! -e "$dir/gh-fails" ]] || { echo "HTTP 502" >&2; exit 1; }
case "$2" in
repos/rust-lang/rust-clippy/commits/*)
	awk -v rev="${2##*/}" '$1 == rev { print $2 }' "$dir/dates" ;;
repos/rust-lang/rust-clippy/contents/clippy_utils/Cargo.toml\?ref=*)
	awk -v rev="${2##*ref=}" '$2 == rev { print "version = \"0.1." $1 "\"" }' "$dir/revs" ;;
"repos/suzuki-shunsuke/pinact/releases?per_page=100")
	cat "$dir/releases.json" ;;
*) exit 1 ;;
esac
"#;

/// The crates dylint-release.sh asks crates.io about.
const DYLINT_CRATES: [&str; 4] = [
    "dylint_linting",
    "dylint_testing",
    "cargo-dylint",
    "dylint-link",
];

/// Dylint releases as `(version, publish time, yanked)`, newest first, with a
/// yanked 6.6.1 that must never be picked.
const DYLINT_RELEASES: [(&str, Option<&str>, bool); 4] = [
    ("6.7.0", Some("2026-12-16T14:30:03.261415Z"), false),
    ("6.6.1", Some("2026-12-12T09:00:00.000000Z"), true),
    ("6.6.0", Some("2026-12-11T20:11:18.778027Z"), false),
    ("6.5.0", Some("2026-12-09T18:52:59.61676Z"), false),
];

const OLD_REV: &str = "21baba9c10c5d179915cae82e6247bc2337872fb";
const MID_REV: &str = "a7fb0ed8a7b593daa6fb8c3d5e161cd9e0d06fb8";
const NEW_REV: &str = "2dd71153b54873bce06a89b65653f346fb528d13";

/// clippy's version bumps, newest first, as `cargo dylint upgrade` finds them.
const REVS: &str = "102 2dd71153b54873bce06a89b65653f346fb528d13 nightly-2026-11-12
101 a7fb0ed8a7b593daa6fb8c3d5e161cd9e0d06fb8 nightly-2026-10-01
100 21baba9c10c5d179915cae82e6247bc2337872fb nightly-2026-08-20
";

const DATES: &str = "2dd71153b54873bce06a89b65653f346fb528d13 2026-11-12T17:06:06Z
a7fb0ed8a7b593daa6fb8c3d5e161cd9e0d06fb8 2026-10-01T09:18:51Z
21baba9c10c5d179915cae82e6247bc2337872fb 2026-08-20T17:51:25Z
";

/// pinact releases as `(tag, publish time, draft, prerelease)`, newest first,
/// across three majors. The draft and the pre-release are newer than every
/// real release and older than every cutoff the tests use, so only their flags
/// keep them out.
const PINACT_RELEASES: [(&str, Option<&str>, bool, bool); 7] = [
    ("v5.1.0", Some("2026-11-01T00:00:00Z"), true, false),
    ("v5.0.3", Some("2026-11-01T00:00:00Z"), false, true),
    ("v5.0.2", Some("2026-10-25T14:07:24Z"), false, false),
    ("v5.0.1", Some("2026-10-22T02:39:19Z"), false, false),
    ("v5.0.0", Some("2026-09-12T04:54:28Z"), false, false),
    ("v4.1.1", Some("2026-07-30T00:23:08Z"), false, false),
    ("v3.10.1", Some("2026-05-15T21:20:56Z"), false, false),
];

/// A directory only one test uses, holding a `bin` of stand-ins and a
/// `package` for the script to work in. Dropping it removes both.
struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(test: &str) -> Self {
        let root = std::env::temp_dir().join(format!("update-deps-{}-{test}", std::process::id()));
        fs::create_dir_all(root.join("bin")).unwrap();
        fs::create_dir_all(root.join("package")).unwrap();
        Self { root }
    }

    fn bin(&self, name: &str, contents: &str) {
        let path = self.root.join("bin").join(name);
        fs::write(&path, contents).unwrap();
        Command::new("chmod").arg("+x").arg(&path).status().unwrap();
    }

    fn data(&self, name: &str, contents: &str) {
        fs::write(self.root.join("bin").join(name), contents).unwrap();
    }

    fn package(&self) -> PathBuf {
        self.root.join("package")
    }

    fn run(&self, script: &str, cutoff: &str) -> Output {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let dirs = std::iter::once(self.root.join("bin")).chain(std::env::split_paths(&path));
        Command::new(script)
            .arg(cutoff)
            .current_dir(self.package())
            .env("PATH", std::env::join_paths(dirs).unwrap())
            .output()
            .unwrap()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// A JSON string, or `null` when there is no value.
fn json_time(time: Option<&str>) -> String {
    time.map_or_else(|| "null".to_owned(), |time| format!("\"{time}\""))
}

/// crates.io's versions response for `name`.
fn crates_io(name: &str, releases: &[(&str, Option<&str>, bool)]) -> String {
    let versions: Vec<String> = releases
        .iter()
        .map(|(num, created, yanked)| {
            format!(
                r#"{{"crate": "{name}", "num": "{num}", "created_at": {}, "yanked": {yanked}}}"#,
                json_time(*created)
            )
        })
        .collect();
    format!(r#"{{"versions": [{}]}}"#, versions.join(", "))
}

/// GitHub's releases list for pinact.
fn github_releases(releases: &[(&str, Option<&str>, bool, bool)]) -> String {
    let items: Vec<String> = releases
        .iter()
        .map(|(tag, published, draft, prerelease)| {
            format!(
                r#"{{"tag_name": "{tag}", "published_at": {}, "draft": {draft}, "prerelease": {prerelease}}}"#,
                json_time(*published)
            )
        })
        .collect();
    format!("[{}]", items.join(", "))
}

/// Runs dylint-release.sh with crates.io serving DYLINT_RELEASES for every
/// crate except `odd_crate`, which gets `odd_releases`.
fn release(
    test: &str,
    odd_crate: &str,
    odd_releases: &[(&str, Option<&str>, bool)],
    cutoff: &str,
) -> Output {
    let sandbox = Sandbox::new(test);
    sandbox.bin("curl", STAND_IN_CURL);
    for name in DYLINT_CRATES {
        let releases = if name == odd_crate {
            odd_releases
        } else {
            &DYLINT_RELEASES[..]
        };
        sandbox.data(&format!("{name}.json"), &crates_io(name, releases));
    }
    sandbox.run(DYLINT_RELEASE, cutoff)
}

/// A package pinned to the 0.1.100 rev, with `cargo` and `gh` stand-ins.
fn clippy_sandbox(test: &str) -> Sandbox {
    let sandbox = Sandbox::new(test);
    sandbox.bin("cargo", STAND_IN_CARGO);
    sandbox.bin("gh", STAND_IN_GH);
    sandbox.data("revs", REVS);
    sandbox.data("dates", DATES);
    let package = sandbox.package();
    fs::write(
        package.join("Cargo.toml"),
        format!("[dependencies]\nclippy_utils = {{ git = \"https://github.com/rust-lang/rust-clippy\", rev = \"{OLD_REV}\" }}\n"),
    )
    .unwrap();
    fs::write(
        package.join("rust-toolchain.toml"),
        "[toolchain]\nchannel = \"nightly-2026-08-20\"\n",
    )
    .unwrap();
    sandbox
}

/// The rev and channel the package's two pinned files name.
fn pins(package: &Path) -> (String, String) {
    let manifest = fs::read_to_string(package.join("Cargo.toml")).unwrap();
    let toolchain = fs::read_to_string(package.join("rust-toolchain.toml")).unwrap();
    let rev = manifest.split("rev = \"").nth(1).unwrap()[..40].to_owned();
    let channel = toolchain
        .split("channel = \"")
        .nth(1)
        .unwrap()
        .trim_end()
        .trim_end_matches('"')
        .to_owned();
    (rev, channel)
}

/// A package whose Makefile pins pinact to `pin`, with a `gh` stand-in serving
/// `releases`.
fn pinact_sandbox(test: &str, pin: &str, releases: &[(&str, Option<&str>, bool, bool)]) -> Sandbox {
    let sandbox = Sandbox::new(test);
    sandbox.bin("gh", STAND_IN_GH);
    sandbox.data("releases.json", &github_releases(releases));
    fs::write(
        sandbox.package().join("Makefile"),
        format!("MIN_AGE_DAYS := 3\n\nPINACT_VERSION := {pin}\n"),
    )
    .unwrap();
    sandbox
}

fn makefile(sandbox: &Sandbox) -> String {
    fs::read_to_string(sandbox.package().join("Makefile")).unwrap()
}

#[test]
fn dylint_release_picks_the_newest_release_when_it_is_older_than_the_cutoff() {
    let output = release("release-newest", "", &[], "2026-12-19T15:00:00Z");
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "6.7.0\n");
    assert!(!stderr(&output).contains("skipped"), "{}", stderr(&output));
}

#[test]
fn dylint_release_skips_a_release_after_the_cutoff_for_the_one_before_it() {
    let output = release("release-young", "", &[], "2026-12-13T23:30:00Z");
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "6.6.0\n");
    assert!(
        stderr(&output).contains(
            "I: skipped cargo-dylint 6.7.0: published 2026-12-16T14:30:03Z, after the cutoff 2026-12-13T23:30:00Z"
        ),
        "{}",
        stderr(&output)
    );
}

#[test]
fn dylint_release_holds_a_release_one_crate_has_no_publish_time_for() {
    let mut undated = DYLINT_RELEASES;
    undated[0].1 = None;
    let output = release(
        "release-undated",
        "dylint-link",
        &undated,
        "2026-12-19T15:00:00Z",
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "6.6.0\n");
    assert!(
        stderr(&output).contains("I: held dylint-link 6.7.0: crates.io gives no publish time"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn dylint_release_skips_a_release_one_tool_crate_has_not_published() {
    let output = release(
        "release-missing",
        "cargo-dylint",
        &DYLINT_RELEASES[1..],
        "2026-12-19T15:00:00Z",
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "6.6.0\n");
}

#[test]
fn dylint_release_fails_when_no_release_is_older_than_the_cutoff() {
    let output = release("release-none", "", &[], "2026-12-01T00:00:00Z");
    assert!(!output.status.success());
    assert_eq!(stdout(&output), "");
    assert!(
        stderr(&output).contains(
            "E: no Dylint release was published for dylint_linting dylint_testing cargo-dylint dylint-link before 2026-12-01T00:00:00Z"
        ),
        "{}",
        stderr(&output)
    );
}

#[test]
fn clippy_upgrade_keeps_the_newest_rev_when_it_is_older_than_the_cutoff() {
    let sandbox = clippy_sandbox("clippy-newest");
    let output = sandbox.run(CLIPPY_UPGRADE, "2026-12-13T23:30:00Z");
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        pins(&sandbox.package()),
        (NEW_REV.to_owned(), "nightly-2026-11-12".to_owned())
    );
}

#[test]
fn clippy_upgrade_skips_a_rev_after_the_cutoff_for_the_version_before_it() {
    let sandbox = clippy_sandbox("clippy-young");
    let output = sandbox.run(CLIPPY_UPGRADE, "2026-11-12T12:00:00Z");
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        pins(&sandbox.package()),
        (MID_REV.to_owned(), "nightly-2026-10-01".to_owned())
    );
    assert!(
        stderr(&output).contains(&format!(
            "I: skipped clippy_utils {NEW_REV} on nightly-2026-11-12: committed 2026-11-12T17:06:06Z, after the cutoff 2026-11-12T12:00:00Z"
        )),
        "{}",
        stderr(&output)
    );
}

#[test]
fn clippy_upgrade_holds_the_pins_when_github_gives_no_commit_time() {
    let sandbox = clippy_sandbox("clippy-undated");
    sandbox.data("dates", &DATES.replace("2026-11-12T17:06:06Z", "null"));
    let output = sandbox.run(CLIPPY_UPGRADE, "2026-12-13T23:30:00Z");
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        pins(&sandbox.package()),
        (OLD_REV.to_owned(), "nightly-2026-08-20".to_owned())
    );
    assert!(
        stderr(&output).contains(&format!(
            "I: held clippy_utils at {OLD_REV}: GitHub gives {NEW_REV} no commit time"
        )),
        "{}",
        stderr(&output)
    );
}

#[test]
fn clippy_upgrade_restores_the_pins_and_fails_when_github_fails() {
    let sandbox = clippy_sandbox("clippy-gh-fails");
    sandbox.data("gh-fails", "");
    let output = sandbox.run(CLIPPY_UPGRADE, "2026-12-13T23:30:00Z");
    assert!(!output.status.success());
    assert_eq!(
        pins(&sandbox.package()),
        (OLD_REV.to_owned(), "nightly-2026-08-20".to_owned())
    );
}

#[test]
fn clippy_upgrade_leaves_a_package_already_on_the_newest_rev() {
    let sandbox = clippy_sandbox("clippy-current");
    sandbox.data(
        "revs",
        &REVS
            .replace(NEW_REV, OLD_REV)
            .replace("nightly-2026-11-12", "nightly-2026-08-20"),
    );
    let output = sandbox.run(CLIPPY_UPGRADE, "2026-12-13T23:30:00Z");
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        pins(&sandbox.package()),
        (OLD_REV.to_owned(), "nightly-2026-08-20".to_owned())
    );
    assert!(
        stderr(&output).contains(&format!(
            "I: clippy_utils stays at {OLD_REV} on nightly-2026-08-20"
        )),
        "{}",
        stderr(&output)
    );
}

#[test]
fn pinact_release_moves_the_pin_to_a_newer_major_older_than_the_cutoff() {
    let sandbox = pinact_sandbox("pinact-newest", "v3.10.1", &PINACT_RELEASES);
    let output = sandbox.run(PINACT_RELEASE, "2026-12-13T23:30:00Z");
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(makefile(&sandbox).contains("\nPINACT_VERSION := v5.0.2\n"));
    assert!(
        stderr(&output).contains("I: pinact v3.10.1 -> v5.0.2, published 2026-10-25T14:07:24Z"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn pinact_release_skips_a_release_after_the_cutoff_for_the_one_before_it() {
    let sandbox = pinact_sandbox("pinact-young", "v3.10.1", &PINACT_RELEASES);
    let output = sandbox.run(PINACT_RELEASE, "2026-10-24T00:00:00Z");
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(makefile(&sandbox).contains("\nPINACT_VERSION := v5.0.1\n"));
    assert!(
        stderr(&output).contains(
            "I: skipped pinact v5.0.2: published 2026-10-25T14:07:24Z, after the cutoff 2026-10-24T00:00:00Z"
        ),
        "{}",
        stderr(&output)
    );
}

#[test]
fn pinact_release_skips_a_young_major_for_the_newest_release_of_the_major_before_it() {
    let sandbox = pinact_sandbox("pinact-young-major", "v3.10.1", &PINACT_RELEASES);
    let output = sandbox.run(PINACT_RELEASE, "2026-09-01T00:00:00Z");
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(makefile(&sandbox).contains("\nPINACT_VERSION := v4.1.1\n"));
    assert!(
        stderr(&output).contains(
            "I: skipped pinact v5.0.0: published 2026-09-12T04:54:28Z, after the cutoff 2026-09-01T00:00:00Z"
        ),
        "{}",
        stderr(&output)
    );
}

#[test]
fn pinact_release_holds_a_release_with_no_publish_time() {
    let mut undated = PINACT_RELEASES;
    undated[2].1 = None;
    let sandbox = pinact_sandbox("pinact-undated", "v3.10.1", &undated);
    let output = sandbox.run(PINACT_RELEASE, "2026-12-13T23:30:00Z");
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(makefile(&sandbox).contains("\nPINACT_VERSION := v5.0.1\n"));
    assert!(
        stderr(&output).contains("I: held pinact v5.0.2: GitHub gives it no publish time"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn pinact_release_keeps_the_pin_when_no_newer_release_qualifies() {
    let sandbox = pinact_sandbox("pinact-none", "v5.0.2", &PINACT_RELEASES);
    let output = sandbox.run(PINACT_RELEASE, "2026-12-13T23:30:00Z");
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(makefile(&sandbox).contains("\nPINACT_VERSION := v5.0.2\n"));
    assert!(
        stderr(&output).contains(
            "I: pinact stays at v5.0.2: no newer release was published before 2026-12-13T23:30:00Z"
        ),
        "{}",
        stderr(&output)
    );
}

#[test]
fn pinact_release_fails_with_the_makefile_untouched_when_github_fails() {
    let sandbox = pinact_sandbox("pinact-gh-fails", "v3.10.1", &PINACT_RELEASES);
    sandbox.data("gh-fails", "");
    let output = sandbox.run(PINACT_RELEASE, "2026-12-13T23:30:00Z");
    assert!(!output.status.success());
    assert!(makefile(&sandbox).contains("\nPINACT_VERSION := v3.10.1\n"));
}
