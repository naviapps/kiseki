# Sparkle release checks

This MIT-licensed Rust library verifies versioned Sparkle appcasts and their
artifacts. Kiseki release preparation and the Homebrew tap share it.

Add it as a Cargo Git dependency at a reviewed full commit of this repository.

```toml
[dependencies]
sparkle-release = { git = "https://github.com/naviapps/kiseki.git", rev = "FULL_COMMIT_SHA" }
```

Call `verify_build_advance` with the candidate build and current published
appcast. For the candidate appcast, call `Enclosure::parse` with the expected
version and artifact URL. Compare `Enclosure::build` with the expected build,
then call `Enclosure::verify_artifact` with the artifact, expected checksum,
and trusted Sparkle public key. The caller selects the release, artifact, and
trusted key.

With Rust 1.99.1 or later selected, run the library tests from the repository
root.

```sh
cargo test --locked --manifest-path tools/sparkle-release/Cargo.toml
```
