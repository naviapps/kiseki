# Kiseki

Kiseki is a macOS gesture app for running app and system actions with a mouse or trackpad.
Hold a secondary click, draw, and release to run shortcuts or arrange windows from
wherever your pointer is.

This public repository hosts Kiseki releases and support. The app source is
maintained separately and is not required to install Kiseki.

## Download

[Download Kiseki](https://kisekiapp.com) for macOS 26 or later.
Find versioned downloads and release notes on the
[Kiseki releases page](https://github.com/naviapps/kiseki/releases).

### Verify a direct download

Follow the DMG verification steps in the
[installation guide](https://kisekiapp.com/getting-started#install) with `Kiseki.dmg`
and `SHA256SUMS` from the same release. macOS checks the app's
signature and notarization when you open the downloaded app.

## Homebrew

The official [Navi Apps Tap](https://github.com/naviapps/homebrew-tap#install)
documents installation, updates, and removal. It installs the same signed and
notarized DMG as the direct download on Apple silicon and Intel Macs.

## Guides

- [Getting started](https://kisekiapp.com/getting-started) covers installation, your first gesture, and troubleshooting.
- [Official presets](https://kisekiapp.com/presets): ready-made app settings and import instructions.
- [Plans and activation](https://kisekiapp.com/billing): Free and Pro, license activation, and purchase help.

## Support

Use [GitHub Issues](https://github.com/naviapps/kiseki/issues) for public bug reports,
feature requests, and support questions. The bug report form prompts for the
diagnostic details. Email [Kiseki support](mailto:support@kisekiapp.com) for billing,
activation, refunds, or private account details. Follow the
[security policy](SECURITY.md) to report vulnerabilities privately. Keep license
keys, tokens, payment details, and personal data out of public reports.

## SDKs and developer tools

Each repository documents how to use its SDK or tool in a separate project.

- Run desktop actions, manage application lifecycle, and query or control
  windows on macOS and Windows. [Desktop Automation](https://github.com/naviapps/desktop-automation)
- Recognize and render pointer gestures. [Pointer Gestures](https://github.com/naviapps/pointer-gestures)
- Save and recover configuration bytes, or read and write preset documents.
  [Configuration Storage](https://github.com/naviapps/configuration-storage) ·
  [Preset Documents](https://github.com/naviapps/preset-documents)
- Integrate system permission checks or a licensing provider.
  [System Permissions](https://github.com/naviapps/system-permissions) ·
  [Software Licensing](https://github.com/naviapps/software-licensing) ·
  [Polar adapter](https://github.com/naviapps/software-licensing-polar)
- Build, distribute, and verify Rust SDKs, or run jobs in isolated virtual machines.
  [Rust SDK Tooling](https://github.com/naviapps/rust-sdk-tooling) ·
  [VM Runner](https://github.com/naviapps/vm-runner)
- Verify Sparkle appcasts and release artifacts in Rust.
  [Sparkle release checks](tools/sparkle-release/README.md)
