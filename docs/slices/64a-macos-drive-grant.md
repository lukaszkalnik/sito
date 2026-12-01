---
status: ✅ done
release: v0.16.1
---

# Slice 64a – The release build keeps the drive grant on macOS

Found on 2026-12-01 while testing [slice 64](64-cleanup-from-testing.md) point 6.

## Problem

After resetting the permission (`tccutil reset SystemPolicyRemovableVolumes io.github.lukaszkalnik.sito`), the installed v0.16.0 asked **three times** for access to the external drive on start; the debug bundle asked once, also with three threads waiting on the drive. Restarting the installed v0.16.0 without a reset asked again (checked by the user): macOS never keeps the answer for the release build, so it asks on every start, once per access that comes in while no answer is stored.

## Cause

The release bundle is a universal binary (`--target universal-apple-darwin`) that is only linker-signed: the bundle itself is not signed (`codesign -d -r- /Applications/Sito.app` says "code object is not signed at all"), so it has no designated requirement, and TCC has nothing to store a grant against. The debug bundle is a thin arm64 binary whose ad-hoc signature has a designated requirement (its cdhash), so its grant is kept.

## Fix

`bundle.macOS.signingIdentity: "-"` in `src-tauri/tauri.conf.json`: Tauri signs the whole bundle ad-hoc, which gives it a designated requirement (its cdhash). A new version still has another cdhash, so macOS asks once after each update until the app is signed with a Developer ID ([slice 50](50-macos-code-signing.md)); within a version it asks once and keeps the answer.

## Testing

- Done on 2026-12-01 with a local universal release bundle (`npm run tauri build -- --target universal-apple-darwin --bundles app`): the bundle is signed as `io.github.lukaszkalnik.sito`, `codesign -d -r-` shows a designated requirement (one cdhash per architecture), `codesign --verify --deep --strict` passes, and Tauri turned on the hardened runtime; grid and viewer work. With the permission reset and the last folder on the external drive (34 000 photos): one prompt (counted by the user); after a restart without a reset: no prompt.
- Done on 2026-12-01 with the DMG of the v0.16.1 release, installed over v0.16.0: the bundle has a designated requirement (one cdhash per architecture) and passes `codesign --verify --deep --strict`; the first start asked once for the external drive, a restart did not ask (counted by the user). Gatekeeper's handling of the downloaded DMG is unchanged (it was unsigned before; an ad-hoc signature is not a Developer ID either).
