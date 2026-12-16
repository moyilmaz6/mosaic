# Release

How Kiln and Mosaic reach the people who use them. Decided with MOY on 7 December 2026.

- The repository is `moyilmaz6/mosaic`, and it is public. Kiln, the baker, and Mosaic, the renderer, keep their names.
- Commits follow Conventional Commits, and the version follows from them: `fix:` raises the patch, `feat:` the minor.
- A breaking change, marked `!`, raises the minor too; nothing raises the major. MOY on 11 December 2026, shown a
  Release PR that proposed v1.0.0 after three `!` commits: "Don't make a major version."
- Every push to `main` updates one Release PR that holds the next version. Merging it tags the version and releases
  it. The first release is `v0.1.0`. There is no changelog.
- Our own GitHub Action, on the GitHub API, does all of it: the Release PR, the build, the GitHub Release and the
  Homebrew formula.
- GitHub is the only place anything is published: no npm, Maven, crates.io or Swift registry.

## Install

| What | How |
| --- | --- |
| Kiln, the CLI | `brew install moyilmaz6/tap/kiln`, from `moyilmaz6/homebrew-tap`, which each release updates |
| Mosaic, the CLI | `brew install moyilmaz6/tap/mosaic`, the same way. `mosaic check` checks a look before it is published |
| Kiln, the crate | `kiln = { git = "https://github.com/moyilmaz6/mosaic", tag = "vX.Y.Z" }` |
| Swift | The repository's URL in Xcode; SwiftPM fetches the framework from the Release |
| TypeScript | `npm install` the tarball's URL on the Release |
| Kotlin | The AAR from the Release, added to the app |

Kiln bakes; it does not install the SDKs.

## Hosting

Baked archives and looks live in one Cloudflare R2 bucket at `maps.moyilmaz.com`. MOY's projects and the demo on
moyilmaz.com read the same URLs.
