# GT99 Mod Manager | Package workflow

**Review draft · 30 Dec 2026 · Windows retail 0.9.3 · private.4 baseline**

Start with one package list and one way to apply changes. Keep the current wheel renderer, purchase IDs and YAML editor intact. The first milestone is a read-only preview of exactly what Enable would do.

**Build order**　Measure → discover and plan → compose safely → replace controls → speed up setup → migrate and verify. [Timing evidence](#timing-evidence) · [Disk budget](#disk-budget) · [Source map](#source-map)

## What the player sees

| Mods | Selected package |
| --- | --- |
| **GT Auto Rims** · Off | **GT Auto Rims** · Cosmetic · private.4 |
| Menu Accent · Off | Choose wheels in GT Auto. Each set costs 2,000 Cr. Original is free. |
| Native track · In game | Requires GT2 ✓ · Available designs from GT1–4 · First setup needed |
| **Add mod** | **Enable** |

Selecting a row only shows details. **Enable** includes first-time initialization and any required support in one review. Show affected profiles, executable changes, trusted components, estimated time and space inline. One Apply, one progress view, one Cancel before commit. Afterward show **Disable** and only relevant actions below the description. Offer **Initialize** separately only for optional preparation. After content changes show **Refresh designs** with the affected titles. Blocked rows explain the reason and remedy. Keep Restore original at installation level.

**Events** keeps standalone YAML, page folders, the editor, individual selections and Pause all. Import and editing leave the executable alone. Enabling the first page resolves playback support automatically. Show how many existing JSON files could also activate. Later page changes publish data only. Pausing all retains selections. Disabling the last page leaves support available until Pause all or Restore, avoiding needless rewrites. Normal launch is always `game.exe`, with the manager closed.

## Working list in delivery order

### 1. Freeze the baseline and measure the two waits

- [ ] Capture stock, Events, Rims and combined fixtures outside the repo. Use the release ZIP, not loose lab binaries. Record executable, mounts, stable design numbers, caches, pack receipts, history and disposable career hashes.
- [ ] Time three runs each on the same machine and title set. Separate empty design cache, warm reopen, one changed donor, recipient-only addition, renderer update, YAML import and both toggles. Log per-stage wall time, bytes read/written, cache hits, retries and high-water space. Report ranges and medians, with OS cache conditions.
- **Pass** when timings distinguish UI scan, image verification/reconstruction, YAML compilation, title inspection, model conversion, face/mesh generation, compression, assembly and publish. Preserve the baseline for comparison. No speed promise yet.

### 2. Add read-only discovery and planning in Rust

- [ ] Route bounded archive contents before copying. Native `mod.txt` / `gtl-mod 1` stays in MODS with the existing car/track parser and **Library → Mods** handoff. Preserve existing event archives and JSON. Keep trusted `gt99-manager/compatibility-1` support packages behind a legacy adapter. Store new managed packages separately from retail MODS. Reject ambiguous roots, unknown schemas, duplicate IDs, unsafe paths, links and excessive expansion.
- [ ] Introduce `manifest.json` with a distinct format. The proposed Rims descriptor below references a reviewed recipe. Use separate package, schema, manager API and capability versions.

```json
{
  "format": "gt99-manager/package-1",
  "id": "gt99.manager.rims", "version": "0.2.0-private.4",
  "kind": "managed-logic", "category": "cosmetic", "managerApi": 1,
  "name": "GT Auto Rims", "description": "Choose wheels in GT Auto.",
  "target": "windows-0.9.3", "recipe": "wheel-shop/3",
  "provides": ["gtauto.rims/3"],
  "requires": [{"capability": "content.gt2/1", "reason": "GT Auto needs the GT2 parts shop."}],
  "conflicts": [],
  "actions": [
    {"type": "initialize", "resource": "designs", "mode": "on-enable"},
    {"type": "refresh", "resource": "designs", "when": "stale"}
  ]
}
```

- [ ] Validate a closed union. Initialize takes a recipe-owned resource and mode `on-enable|manual`. Refresh takes a resource and condition `stale|ready`. Settings takes a schema ID with bounded booleans, enums or integers. The host owns labels, state checks, buttons and dispatch. Reject unknown fields, commands, executable paths, scripts and markup. Enable/Disable belong to the host.
- [ ] Resolve exact capability versions and package version ranges. Requirements and conflicts each name a capability or package ID, version constraint and reason. Detect cycles, incompatible providers, overlapping writes, exclusive mounts and missing installed records. Name both owners and the contested resource in errors. Events supplies `career.events/playback-2`. Rims needs no Events dependency. Check installed records and stock fingerprint, independent of region or test car IDs.
- [ ] Expose `inventory`, `plan` and `apply` through the pinned adapter. Inventory returns package ID, version, origin, trust, status, reason and available actions. Plan returns the resolved changes, byte estimates, warnings and token. Apply accepts only a current token and streams stage progress.
- **Pass** when discovery and Play never install, update or run package code. An untrusted package cannot authorize itself with its own hashes. Bind reviewed recipes and every executable payload to an independently trusted release catalogue. First ship a pinned catalogue. New code requires review and a trusted catalogue update. Data-only packages can reuse existing recipes.

### 3. Make selection drive one transaction

- [ ] Return a plan token binding the installation, current image, selected package hashes, dependencies, content fingerprints, ownership and space estimate. Under one installation lock recheck the token, game closed, configuration, write access and free space. Explain protected folders without automatic elevation.
- [ ] Keep one verified stock backup at `EVENTS/GT99LAB/game.093.original`. The existing launch reader reads that exact path (`compatibility/reader/Install.cs:125`). Record first ownership so a Rims-first backup can coexist with a new Events ledger. Never reset missing history on a previously managed Events install. Coordinate writes with the reader's sync lock.
- [ ] Rebuild the requested set from stock in deterministic recipe order. Preserve the reviewed Events layout before the Rims extension when both are present. Include computed headers, sections, shader edits, paths and generated mounts in conflict checks. Reject unsupported combinations. Keep the reviewed reader when required, with no separate Player install.
- [ ] Stage changed files on the same volume. Journal before/after hashes, ownership, prior selection and reversible moves before publication. Keep prior files until verification. Replace the executable last for image changes, use a durable generation marker for data-only changes. Verify the whole set, then finalize receipts. On failure restore the previous selection. On restart reconcile the journal against verified state, stop on foreign changes. Never overwrite unowned files.
- **Pass** all four states in either order, idempotent reapply, pause/resume, restore, canceled review, stale token, low space, locked game, changed reader/config, interrupted swaps and failed YAML publication. No partial activation, duplicated permanent images or changed unrelated files.

### 4. Replace the toolbar controls and prove extensibility

- [ ] Reuse the WinForms list, description and action area. Replace feature booleans with package rows and typed plan results. Route Add and drop through the same classifier. Move global Events controls into Events. Wire progress and cancellation through Bridge. Opening a folder only reports available updates.
- [ ] Ship Rims as an optional external package, discoverable when bundled or imported. Put the descriptor, hooks, shader and compiler/renderer references in the reviewed distribution. Isolate legacy recognition. Extract layout transforms behind a trusted recipe interface first. Metadata alone cannot reproduce the private.4 image.
- **Pass** with an unchanged manager binary. Drop a second independent **Menu Accent** package using a previously reviewed, bounded colour-setting recipe, change an enum, enable alongside Rims and Events, verify the visible result in retail, then disable it alone. Establish a safe retail colour target before this test. No package-name branch or new manager build for the fixture.

### 5. Reduce first setup and repeat work

- [ ] Profile GT4 model and stock jobs separately. Test reusing decoded template inputs within a bounded batch and eliminating repeat reads before changing formats. Keep direct OVol reads, compact seekable RIM3 blocks and runtime fitment. Key reusable work by relevant source records, template dependencies, converter/schema and number table. Rebuild only affected entries. Preserve numbering and missing-source fallback.
- [ ] If full preparation still dominates, trial an explicit GT2-first setup with optional additional titles. Show incomplete coverage and never silently drop already fitted designs. Gate any lazy donor conversion on measured first-preview latency and identity parity. No background compiler, copied volumes, prebuilt cars or paint trees.
- [ ] Reuse one verified inventory snapshot per operation. Recheck at commit. Avoid repeated full-image reconstruction during browsing. Measure YAML checks separately.
- [ ] Replace fixed prompts with **Additional space needed during setup** and **Extra space kept afterward** when material. Compute the maximum simultaneous new allocation by drive across stages, including cache misses, candidate, any rollback copies, scratch, receipts and filesystem margin. Subtract only verified reuse. Show the net retained delta after cleanup. Recheck free space as actual sizes become known and before commit. Test low-space failure at each stage.
- **Pass** with zero donor compiles on warm reopen, recipient-only addition, Events changes and renderer-only upgrades. Unchanged mounts retain timestamps. Show a repeatable cold-time improvement with equivalent available designs, purchases and frame behaviour before shipping.

### 6. Migrate and release safely

- [ ] Recognize verified private.4 and private.3 receipts, mounts and caches. Preview migration, reuse matching designs, preserve purchases and variant bits. Adopt one verified stock copy and keep legacy recovery files until rollback and restore are proven. Offer separate cleanup only for verified redundant owned files.
- [ ] Preserve Events 1.1. For recognized 1.0 or GT99LAB RC8/9, offer reviewed restore and recompose with existing history. Private.1/.2 require their matching removal tool first. Unknown images, damaged backups or incomplete legacy transactions require recovery before writes. Preserve YAML, JSON, IDs, selections, MODS and saves. Explain Original before vanilla play and no refunds.
- **Pass** via the packaged manager and ordinary retail launch on disposable Windows installs. Check GT1 faces and tyres, GT3/4 fitted display, garage switching, GT2 day/night and RM, restart and missing/returning titles. Verify stock restoration and unchanged career files across manager operations. Ship updated guides and notices together. Keep original contributions CC0 and third-party terms intact.

## Audit notes for implementation

**Release checked.** Under `D:\Gt99\Wheel-Lab\Rims\Order`, use `GT99-Mod-Manager-Rims-0.2.0-private.4-win64.zip` (5,205,779 bytes, 15,131,645 unpacked). SHA-256 `2b8014e9da9842e68e3a5b9d0b18352cad3512d074f31f55a3f1ed3c17465f80`. ZIP checks and all 38 listed sizes and hashes passed, plus the manifest itself as file 39. The loose App folder differs. The manager repo README still describes rc.2.

Both support archives use `gt99-manager/compatibility-1`, target `windows-0.9.3`, require GT2 and identify the same stock image. Events 1.1.0 (141,480 bytes) has 36 writes, hooks, result and reader hashes. Rims private.4 (9,964 bytes) has 31 writes, two display edits, hooks, shader, Events image hash and matching external compiler/DLL hashes. The declared byte ranges do not overlap. The two recipes also manipulate shared executable layout outside those lists.

**Entry point checked.** Ran the ZIP's WinForms entry point with its remembered path redirected to the restored disposable Mixed fixture. Mods showed zero entries despite bundled Rims. Events showed four. Canceled both toolbar dialogs. All 56 checked files across game.exe, MODS, EVENTS, RIMS and saves retained hashes and write times. The UI asked for **500 MB** and **200 MiB** respectively for Rims and Events. The embedded guide says **110 MiB** for Events. No install or race was run in this audit. The exact reported debug career remains unverified.

### Timing evidence

The compiler in `Hot/work` matches the ZIP by SHA-256. Earlier `Hot/cold1–4.log` runs time per-title compilation, excluding manager overhead. These are individual observations.

| Seconds | GT1 | GT2 | GT3 | GT4 | Sum |
| --- | ---: | ---: | ---: | ---: | ---: |
| Initial scan | 0.429 | 3.439 | 1.069 | 3.366 | 8.303 |
| Whole compile | 0.87 | 6.93 | 17.64 | 102.30 | 127.74 |

About **98.9 s** followed GT4 inspection. Of 1,895 jobs, 1,678 records were prepared. The matching cache contains 1,106 independent models and 572 stock entries. The generated compiler reads Car/TexSet in inspection and again in `load_set`, uses common template inputs for independent models, then builds a face and four packets for 3D designs. The logs cannot yet separate conversion, I/O and compression costs. A faster directory scan alone has limited upside.

`Order/mix-order*.log` and the wheel repo's `retail-dynamic/Private4.md` report about 26 s migration, 20.1–22.9 s Events resume/pause, 28.5 s Rome activation, 11.0/18.7 s Rims off/on and 16.3 s restore. Events toggles left designs and mounts unchanged. Profile repeat validation separately from cold compilation.

### Disk budget

- Four verified design files plus hashes total **14,197,873 B**. The private.4 report adds **246,566 B** shop and **1,777,048 B** renderer. Total **16,221,487 B**, excluding image growth, backup and receipts. Zero prebuilt cars.
- After restore, Mixed still holds two verified **57,074,688 B** stock copies and one **57,213,440 B** Events image. These three files total **171,362,816 B**. Moving to one stock copy can save **114,288,128 B** on this fixture once legacy rollback no longer needs them.
- First Events setup from stock models **109.1 MiB peak / 54.7 MiB retained** using backup + candidate + 129,536 B reader, then subtracting the replaced stock image. The guide measured 109.12 MiB peak.
- For both together with one backup, a roughly 60 MB combined candidate, reader and the measured Rims data imply **about 127 MiB peak / 73 MiB retained** above stock. This is a proposed layout estimate before scratch, allocation margin, small files or extra rollback copies. Measure real peaks before using estimates in UI. Never add both first-install budgets together.

### Source map

Relative to `tools/gt99-compat` unless noted.

| Area | Current seam |
| --- | --- |
| WinForms | `manager/Manager.cs` toolbar 105–106, ShowTab/ShowPack, Scan 350–356 auto-refresh, import 430–455, Confirm/EventOptions/RimOptions 465–535. `Bridge.cs` exposes feature flags and buffers process output. |
| Inventory | `src/library.rs` play auto-refresh, import filename exception, package routing, scan. `src/yaml.rs` describe recompiles on scan. Keep editor, validation and history. |
| Transactions | `src/main.rs` fingerprint, dispatch and publish_event rollback. `src/compatibility.rs` pinned Events build and transition. `src/rims.rs` checked_base, construct_version, info, cache, publish/recover, switch_base, upgrade_renderer and change. Update original-image access in content.rs and worker.rs too. |
| Packaging | Wheel repo `retail-dynamic/Build.ps1` pins RIM_PACKAGE at build time. See package.py, archive.py, prepare.py, blocks.rs, runtime.rs and `retail-rims/compiler.rs`. Keep OpenGTLegacy as a build reference only. |
