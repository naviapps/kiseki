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
then call `Enclosure::verify_artifact` with the artifact, expected checksum,
and trusted Sparkle public key. The caller selects the release, artifact, and
trusted key.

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

From a clean, committed checkout with complete history, install
[SDK Tooling](https://github.com/naviapps/rust-sdk-tooling#use-a-pinned-revision)
at the revision in [`sdk-tooling.toml`](../../sdk-tooling.toml). Then run its
independent Rust consumer check.

```sh
sdk-tooling rust-consumers
```

The [shared distribution workflow](https://github.com/naviapps/rust-sdk-tooling/blob/main/docs/REFERENCE.md#hosted-distribution)
runs the locked tests and the independent consumer with Rust 1.99.1 on Linux.
It runs the [distribution plan](../../sdk-tooling.toml) at the requested published commit.

To check a specific published Git revision directly, create a separate Cargo
project outside the Kiseki checkout and copy the example into it. Replace
`FULL_COMMIT_SHA` with the reviewed commit and the example path with the location
of your Kiseki checkout.

```sh
cargo +1.99.1 new --bin sparkle-release-client
cd sparkle-release-client
cargo +1.99.1 add sparkle-release --git https://github.com/naviapps/kiseki.git --rev FULL_COMMIT_SHA
cp /path/to/kiseki/fixtures/consumers/rust/src/main.rs src/main.rs
cargo +1.99.1 run --locked
```
