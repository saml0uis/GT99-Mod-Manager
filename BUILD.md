# GT99 Mod Manager · standalone 0.3.0-rc.1

Use a fresh Windows x64 PowerShell 7 session, Python 3.10, .NET Framework 4.8, Visual Studio 2022 Community with C++ MSVC 14.44.35207, Windows SDK, Roslyn and Rust 1.92.0 MSVC. Set CARGO_HOME to the registry cache containing the Cargo.lock dependencies. The build runs offline and uses a fresh output directory outside the repo and any retail installation.

```powershell
.\tools\gt99-compat\manager\Private.ps1 -Out X:\builds\manager -Worker X:\inputs\worker.json -Compatibility X:\inputs\Events-0.9.3.gtmod
```

This is the tested input mode. The evaluator comes from MeasureProfile.py and Events from Compatibility.py. Both input digests are pinned in the scripts. To regenerate those inputs instead, pass -Original X:\fixtures\game.exe in place of -Worker and -Compatibility with the stock 0.9.3 binary. Only the original hash is supported. The input executable stays out of the release. The stage generates the pinned comparison tables from benchmarks and pins the compiled adapter in the WinForms executable. Private.py permits only the application, adapter, Events profile, measurements, README and notices, plus their manifest. The dist directory gets a ZIP and checksum. PackageManifests.py generates an optional data-only development example outside the distribution.

## Independent packages

The build needs no wheel repository, wheel archive or previous manager ZIP. The only reviewed managed logic trust inputs are the two lowercase SHA-256 lines in tools/gt99-compat/src/approved.txt. They identify the complete separately released .gtmod and the compatibility profile inside it, in that order. Authorize a new digest only after reviewing its source, dependencies, assets, profile and rebuild. A descriptor, filename or package ID cannot authorize a compiler or DLL. Keep earlier receipt and renderer digests for upgrades. Archive identity includes compression and documentation. Do not recompress a published .gtmod.

The manager uses package-1 metadata and closed action schemas. A single-manifest managed-data mod can supply menu-text/1. Reviewed extensions may provide a short usage string. The wheel-shop/3 handler accepts the exact approved archive only. Import stores the archive by digest under GT99Manager/packages. Planning verifies package bytes and estimates the stage on the game drive. Apply alone may materialize the approved compiler in a temporary directory under RIMS. The original backup is shared with Events. Existing installations missing their external archive get an import-only state before full executable verification.

For local verification extract the ZIP alone, import the external archive from another folder in Mods and test Enable, Restore and Events on disposable data. An active combined preview or standalone private.6 package should offer Refresh after import. Compare the original backup, cache hashes and timestamps, saved purchases and stock executable on restore. Verify a modified archive fails without changing game files. Do not distribute test careers, title data or local diagnostic tools.

To smoke-test the standalone build, run python -B tools/gt99-compat/manager/VerifyPackages.py X:\builds\manager\Portable X:\fixtures\game.exe X:\scratch with an existing empty scratch folder. The script creates a disposable game executable copy without title volumes or saves. It checks package rejection, stale plans and reversible settings.
