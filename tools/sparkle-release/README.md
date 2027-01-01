# sparkle-release

Verifies [Sparkle](https://sparkle-project.org) appcasts, release builds and artifacts in Rust. Kiseki's
release preparation and the [Homebrew tap](https://github.com/naviapps/homebrew-tap) share it.

## Usage

The crate is not on crates.io. Pin a full commit and keep `Cargo.lock` in version control:

```toml
[dependencies]
sparkle-release = { git = "https://github.com/naviapps/kiseki.git", rev = "FULL_COMMIT_SHA" }
```

```rust,no_run
use sparkle_release::{Enclosure, verify_build_advance};
use std::fs::{self, File};

# fn main() -> Result<(), Box<dyn std::error::Error>> {
// Before a release: the new build must exceed every published one.
verify_build_advance("43", File::open("published-appcast.xml")?)?;

// After a release: the artifact must match its appcast and your public key.
let appcast = fs::read("appcast.xml")?;
let release = Enclosure::parse(&appcast, "1.2.3", "https://example.com/App.dmg")?;
assert_eq!(release.build(), "43");
release.verify_signed_artifact(File::open("App.dmg")?, "BASE64_PUBLIC_KEY", None)?;
# Ok(())
# }
```

[`examples/verify.rs`](https://github.com/naviapps/kiseki/blob/main/tools/sparkle-release/examples/verify.rs)
runs all checks on a small signed release.

| To authenticate an artifact with | Use                                                 |
| -------------------------------- | --------------------------------------------------- |
| A trusted Sparkle public key     | `verify_signed_artifact`, optionally with a SHA-256 |
| A trusted SHA-256                | `verify_checksum`                                   |

Both also enforce the length in the appcast and read at most one byte more. Take the key or checksum from
a source you trust, not from the appcast. `verify_artifact` without a key or checksum only checks the
length, which authenticates nothing.

## Appcasts

An appcast can declare a version in the item, in the enclosure or in both. If both exist, they must match.
Without a marketing version, the build number is used. A build number has one to three decimal components
that each fit in 63 bits.

`Enclosure::parse` expects exactly one release in the appcast. `verify_build_advance` accepts any number.

## Development

Run `mise run check` in the repository root with [mise](https://mise.jdx.dev/) and rustup.

## License

[MIT](https://github.com/naviapps/kiseki/blob/main/tools/sparkle-release/LICENSE). Kiseki itself has
[its own terms](https://kisekiapp.com/terms).
