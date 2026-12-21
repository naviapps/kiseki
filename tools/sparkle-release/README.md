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

The library requires Rust 1.99.1 or later. From the repository root, select
the same Rust release as the distribution plan to reproduce its locked tests.

```sh
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
rustup toolchain install 1.99.1 --profile minimal --no-self-update
rustup run 1.99.1 cargo test --locked --manifest-path tools/sparkle-release/Cargo.toml
```

To verify a published Git revision from a separate Cargo project, run the
consumer check with that full commit SHA. It resolves its own dependencies and
checks appcast metadata using synthetic input.

```sh
rustup run 1.99.1 sh tools/sparkle-release/check-git-consumer.sh FULL_COMMIT_SHA
```

The [shared distribution workflow](https://github.com/naviapps/rust-sdk-tooling/blob/main/docs/REFERENCE.md#hosted-distribution)
runs the locked tests and the independent consumer with Rust 1.99.1 on Linux.
It runs the [distribution plan](../../sdk-tooling.toml) at the requested published commit.
