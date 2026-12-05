# Contributing to aveu

Thanks for helping improve aveu. Bug reports, translations, accessibility fixes, and tested code changes are welcome.

[Open an issue](https://github.com/syrrnight/aveu/issues) · [Code of conduct](CODE_OF_CONDUCT.md) · [Report a vulnerability](SECURITY.md)

## Report an issue

Check existing issues, then include the platform, app version or commit, and steps to reproduce. Say what you expected and what happened. For provider or connection issues, include the provider and whether you were signed in. Remove account information, session cookies, and tokens from logs or screenshots before sharing.

## Send a pull request

1. Fork the repository and create a branch from `main`. For changes that affect multiple platforms or alter a feature’s behavior, open an issue first so the intended behavior is clear.
2. Follow nearby code and keep the diff focused. Test the platforms that use the code you changed. Include a before and after screenshot or a short recording for visible changes.
3. Open a pull request that explains what changed, which platforms you verified, and the checks you ran. Keep copyright headers and update [the third-party notices](THIRD_PARTY_NOTICES.md) when you add code, assets, or dependencies that carry attribution or license terms.

## Local checks

Run the commands for the parts you touched. Use `gradlew.bat` in PowerShell.

| Area | Directory | Commands |
| --- | --- | --- |
| Android and TV · JDK 17, Android SDK | `app/android` | `./gradlew :app:testDevDebugUnitTest :tv:testDevDebugUnitTest :shared:jvmTest :sharedUi:jvmTest` and `./gradlew :app:assembleDevDebug :tv:assembleDevDebug` |
| Desktop · Rust and a native toolchain | Repository root | `cargo test --locked --manifest-path app/desktop/Cargo.toml` and `cargo build --locked --release --manifest-path app/desktop/Cargo.toml` |
| Web player and extension · Node.js 22+ and pnpm | `app/web` | `pnpm install --frozen-lockfile`, `pnpm typecheck`, `pnpm test`, and `pnpm build` |
| Listen Together · Node.js and npm | `core/listen-together` | `npm ci` and `npm test` |
| Public website | Repository root | `node website/build.mjs` |

For Listen Together development, `npm start` runs the Node server and `npm run dev:worker` runs the Cloudflare Worker locally. Keep local credentials, packaged binaries, and reference archives out of pull requests.

## Release builds

Run **Release aveu** from the [Actions tab](https://github.com/syrrnight/aveu/actions/workflows/release.yml) on main. Enter the app version without a v prefix and leave the build code blank to use the next number across stable and nightly. Set the desktop Cargo version and web app package version to match the release. Keep the browser extension version at 1.0.0.

The workflow builds Android mobile and TV, Windows and Linux x86-64, Apple Silicon macOS, and the web player. The 1.0.0 release includes the original Chromium and Firefox extension ZIPs. Future releases build the web player using links to those same extension downloads. Review the draft release and its checksums before publishing. Use the same Android signing key for every update. GitHub Actions reads it from the repository signing secrets.

Android and desktop use published stable releases by default. The web player is distributed as a static archive. The macOS build is ad hoc signed and requires macOS 13.4 or later.

### Nightly builds

Every pull request merged into main starts **Nightly aveu** for that exact commit. Nightlies use the current published stable version as their base and have a higher build code, such as `1.0.1-nightly.6` after stable `1.0.1`. The workflow packages signed Android and TV APKs, Desktop, and the web player. Browser extension downloads stay pinned to 1.0.0.

With **Nightly updates** on, Android and desktop can move to newer nightlies and stable releases. With it off, they offer only stable updates. Publish stable builds through the workflow’s **Publish** option so the build number is checked against the latest nightly before publication.
