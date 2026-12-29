# Sparkle release checks

This MIT-licensed Rust library verifies versioned Sparkle appcasts and their
artifacts. Kiseki release preparation and the Homebrew tap share it.

Add it as a Cargo Git dependency at a reviewed full commit of this repository.

```toml
[dependencies]
sparkle-release = { git = "https://github.com/naviapps/kiseki.git", rev = "FULL_COMMIT_SHA" }
```

Keep the consuming application's `Cargo.lock` alongside its manifest.

Call `verify_build_advance` with the candidate build and current published
appcast. For the candidate appcast, call `Enclosure::parse` with the expected
version and artifact URL. Compare `Enclosure::build` with the expected build,
then call `Enclosure::verify_signed_artifact` with the artifact, trusted Sparkle
public key, and optional expected checksum. Call `Enclosure::verify_checksum`
for a checksum-only verification against an independently trusted SHA-256.
Both methods verify the declared artifact length and read at most that length
plus one byte. The caller supplies the expected release identity and trusted
key or checksum.

Existing callers can keep using `verify_artifact(reader, checksum, public_key)`.
It checks every supplied value. Passing `None` for both checks only the length
and computes the digest, which does not authenticate the download.

The verifier accepts item version elements and historical enclosure version
attributes, requires matching values when both are present, and defaults the
marketing version to the build if omitted. Build advancement compares one to
three nonnegative decimal components within the signed 64-bit range.

The library requires Rust 1.99.1 or later. See the
[complete synthetic example](../../fixtures/consumers/rust/src/main.rs) for
appcast parsing, build advancement and signed artifact verification.

## Verification

From the repository root, select Rust through the pinned
[`rust-toolchain.toml`](../../rust-toolchain.toml) and run the locked tests.

```sh
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
rustup install --no-self-update
cargo test --locked
```

Run the independent Cargo consumer from the repository root. Its manifest and
lockfile resolve the verifier independently of the main workspace.

```sh
cargo run --locked --manifest-path fixtures/consumers/rust/Cargo.toml
```

The [repository workflow](../../.github/workflows/check.yml) runs both checks
with the pinned Rust toolchain on Linux. It can also be dispatched manually.

From a local clone containing the reviewed commit, run the following commands
at the repository root. Replace `FULL_COMMIT_SHA` with the published revision.
The temporary project uses the example and library from the same commit.

```sh
revision=FULL_COMMIT_SHA
work=$(mktemp -d)
client="$work/sparkle-release-client"
cargo +1.99.1 new --bin "$client"
git show "$revision:fixtures/consumers/rust/src/main.rs" > "$client/src/main.rs"
cd "$client"
cargo +1.99.1 add sparkle-release --git https://github.com/naviapps/kiseki.git --rev "$revision"
cargo +1.99.1 run --locked
```
