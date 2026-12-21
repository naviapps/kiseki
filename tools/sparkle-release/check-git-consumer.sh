#!/bin/sh
set -eu

usage() {
    printf 'Usage: %s [FULL_COMMIT_SHA [GIT_URL]]\n' "$0" >&2
    exit 2
}

[ "$#" -le 2 ] || usage
revision=${1-$(git rev-parse --verify 'HEAD^{commit}')}
[ "${#revision}" -eq 40 ] || usage
case "$revision" in
    *[!0123456789abcdef]*) usage ;;
esac
git_url=${2-https://github.com/naviapps/kiseki.git}

consumer_dir=$(CDPATH='' cd "${TMPDIR:-/tmp}" && mktemp -d "$PWD/sparkle-release-consumer.XXXXXXXX")
trap 'rm -rf -- "$consumer_dir"' 0
trap 'exit 1' HUP INT TERM
cd "$consumer_dir"

cat > Cargo.toml <<'EOF'
[package]
name = "sparkle-release-consumer"
version = "0.0.0"
edition = "2024"

[workspace]
EOF

mkdir src
cat > src/main.rs <<'EOF'
use sparkle_release::{BuildAdvanceError, Enclosure, verify_build_advance};

const APPCAST: &[u8] = br#"
<rss xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle">
  <channel>
    <item>
      <sparkle:shortVersionString>1.2.3</sparkle:shortVersionString>
      <sparkle:version>42</sparkle:version>
      <enclosure url="https://example.invalid/Kiseki.dmg" length="5"
                 sparkle:edSignature="fixture" />
    </item>
  </channel>
</rss>
"#;

fn main() {
    let enclosure = Enclosure::parse(APPCAST, "1.2.3", "https://example.invalid/Kiseki.dmg")
        .expect("read the fixture appcast");
    assert_eq!(enclosure.build(), "42");
    assert_eq!(enclosure.length(), 5);
    verify_build_advance("43", APPCAST).expect("accept a newer build");
    assert!(matches!(
        verify_build_advance("42", APPCAST),
        Err(BuildAdvanceError::NotNewer { published }) if published == "42"
    ));
}
EOF

cargo add sparkle-release --git "$git_url" --rev "$revision"
cargo run --locked --target-dir "$consumer_dir/target"
