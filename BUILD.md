# GT99 Mod Manager · standalone 0.3.0-rc.4

Use a fresh Windows x64 PowerShell 7 session, Python 3.10, .NET Framework 4.8, Visual Studio 2022 Community with C++ MSVC 14.44.35207, Windows SDK, Roslyn and Rust 1.92.0 MSVC. Set CARGO_HOME to the registry cache containing the Cargo.lock dependencies. The build runs offline and uses a fresh output directory outside the repo and any retail installation.

```powershell
.\tools\gt99-compat\manager\Private.ps1 -Out X:\builds\manager -Worker X:\inputs\worker.json -Compatibility X:\inputs\Events-0.9.3.gtmod
```

This is the tested input mode. The evaluator comes from MeasureProfile.py and Events from Compatibility.py. Both input digests are pinned in the scripts. To regenerate those inputs instead, pass -Original X:\fixtures\game.exe in place of -Worker and -Compatibility with the stock 0.9.3 binary. Only the original hash is supported. The input executable stays out of the release. The stage generates the pinned comparison tables from benchmarks and pins the compiled adapter in the WinForms executable. Private.py permits only the application, adapter, Events profile, measurements, README and notices, plus their manifest. The dist directory gets a ZIP and checksum. PackageManifests.py generates an optional data-only development example outside the distribution.

## Independent packages

Build the manager with the checked-in pins and profiles. The Manager builds without the cosmetic repositories, external .gtmod files or a previous Manager distribution. The custom Events reader ships with the Manager. The desktop application enumerates descriptors in Mods and shows the actions for each. The trusted compatibility adapter is responsible for validation and reversible composition.

- `src/approved.txt` pins both Rims digests. `src/wing-profile.in` pins Wings package, renderer and hook sites. `src/wing-glue.in` contains the reviewed MASM adapter bytes emitted by the Wings build. Paths in this section are relative to tools/gt99-compat.
- `src/lower-profile.in` and `src/recovery-lower.json` come from the reviewed Diffusers build. Verify both against its final .gtmod. The provider registry in `src/wings.rs` validates each supported package and the composed callback. The Manager ZIP omits the cosmetic runtimes. The original Wings composition still uses the RC2 adapter bytes.
- The recovery JSON files are copies of reviewed package descriptors. A verified active layer lacking its stored .gtmod gets only a Disable action. No archive is generated or installed from these records. `manager/Recovery.py stock-game.exe reviewed-rims.gtmod` recreates the recovery spans and hashes in `src/recovery.in` on a maintainer machine.
- Verification reads a bounded set of spans from the existing wheel layer and pins their combined digest. The adapter checks the complete reconstructed executable against the installed image before allowing a change. A missing archive does not unlock fresh installation or code execution. The previous renderer/profile pins remain for upgrades.
- Install never accepts arbitrary executable actions. New runtime releases require source review, a build, both outer and component pins and a matching manifest. Keep earlier release archives intact.

For local verification extract the ZIP alone, import the external archive from another folder in Mods and test Enable, Restore and Events on disposable data. An active combined preview or standalone private.6 package should offer Refresh after import. Compare the original backup, cache hashes and timestamps, saved purchases and stock executable on restore. Verify a modified archive fails without changing game files. Do not distribute test careers, title data or local diagnostic tools.

To smoke-test the standalone build, run python -B tools/gt99-compat/manager/VerifyPackages.py X:\builds\manager\Portable X:\fixtures\game.exe X:\scratch with an existing empty scratch folder. The script creates a disposable game executable copy without title volumes or saves. It checks package rejection, stale plans and reversible settings.
