# Sparkle release checks

This MIT-licensed Rust library verifies versioned Sparkle appcasts and their
artifacts. Kiseki release preparation and the Homebrew tap share it.

## Try the verifier

Run the [synthetic example](../../fixtures/consumers/rust/src/main.rs) from the repository
root with the [pinned Rust toolchain](../../rust-toolchain.toml).

```sh
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
rustup toolchain install --no-self-update
cargo run --locked --manifest-path fixtures/consumers/rust/Cargo.toml
cargo test --locked
```

## Use in another project

Use Rust 1.99.1 or later. Pin a reviewed commit in your Cargo manifest and keep
`Cargo.lock` in version control.

```toml
[dependencies]
sparkle-release = { git = "https://github.com/naviapps/kiseki.git", rev = "FULL_COMMIT_SHA" }
```

1. Check the candidate build against the published appcast with `verify_build_advance`.
2. Pass the expected version and artifact URL to `Enclosure::parse`, then compare
   `Enclosure::build` with the expected build.
3. Use `verify_signed_artifact` with a trusted Sparkle public key and optional
   checksum, or `verify_checksum` with an independently trusted SHA-256.
   Both enforce the declared length and read at most one extra byte.

`verify_artifact(reader, checksum, public_key)` checks every supplied value.
With both options set to `None`, it only checks length and computes a digest.
That alone cannot authenticate the download.

The verifier accepts item version elements and historical enclosure version
attributes, requires matching values when both are present, and defaults the
marketing version to the build if omitted. Build advancement compares one to
three nonnegative decimal components within the signed 64-bit range.

To test that dependency independently, run this from a clone containing the
reviewed commit. Use the same published SHA for the example and library.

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
