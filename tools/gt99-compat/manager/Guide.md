This guide references source-tree examples under tools/gt99-compat/manager/Samples. The standalone distribution excludes those examples.

# GT99 Mod Manager · Guide for 0.3.0-rc.1

Use **GT99 Mod Manager.exe** on Windows x64 with .NET Framework 4.8. Keep the support folder beside it. This unsigned candidate targets the exact Windows **0.9.3** game with a GT2 career. Back up your saves first. For testing, choose a separate writable installation with independent saves. Normal use needs no game copy, Python, compiler, server, external installer or unpacked content library.

## Preview a championship grid

**GT99 selection** leaves opponents to the game. **Player entry** limits apply only to your car. For a measured field, select **Rivals → Fitted override**, set PS or kg limits and choose **Grid pins → Preview grid**. This checks the first circuit and fits the event’s shared field even while later rounds are unfinished. Unpinned rivals still follow the fitted limits. A full page review checks all circuits, rules and events before save or export.

The circuit picker checks the selected direction before adding it. On a closed tarmac circuit, GT99 can extend two or more stored starts to the chosen field size when the installed racing lines support opponents. Stage layouts, single-start tests and short grids without that evidence stay unavailable.

## Make a page

When the manager detects GT99 running, editing pauses until the game closes. The manager then checks the installation again and keeps the selected page if available. Press F5 for a manual refresh.

1. Close GT99, select your installed game.exe and choose **Events → New page** (Ctrl+N). Name the page and first event. Keep the generated folder or choose an unused name. The folder is part of the page identity.
2. In **Race**, choose a sprint or championship. **Add round** searches installed circuits by name or ID. Set laps and grid size including your car. A series needs two or more rounds.
3. **Player entry** controls your car only. Empty limits are unrestricted. **Rivals** selects the driver level and pace range. Keep GT99 selection for native rivals or choose Fitted override. Check PS, kg or both. Use class, tyre, title and model filters to narrow the field. Select **Grid pins** to reserve individual rival slots.
4. **Rewards** sets round payouts, prize, part tier, points and title bonus. Use **+ Race** or **Duplicate** to add a second event. Its unlock can refer to an earlier event on the page. Keep prerequisites before their dependants.
5. **Review page** (Ctrl+Enter) calls the installed-content compiler and solver. Select an event on the left to inspect its result. On a fitted grid, select a measured build and choose **Pin selected kit** to preserve that exact combination. Review again after edits. **Refine grid** is optional.
6. **Export YAML** writes a shareable folder or standalone file into a chosen parent outside GT99. Choose an empty destination for that name. **Save to Events** (Ctrl+S) checks and installs the source only. It closes the editor and returns to the approval screen. Neither action enables a patch.

**Open YAML** inside the editor loads a file or page.yaml as an editable draft. **Import YAML** on the main window installs an existing validated source. A single-file event stays single until you use **Copy page**. Keep a copy before closing. There is no autosave. Only pages that compile against your installed content can be exported in the editor.

## Adapt a YAML page to your installation

1. In **Events**, use **Import YAML** or drop a YAML file or page folder on the manager. Try **Samples/bridge-tour/page.yaml**, which uses all four titles. A compatible source imports normally. Missing references open **Adapt a copy**. To make a variant of a page already in Events, select **Adapt**.
2. Name the copy. For each unresolved row, search the installed list, compare details and choose **Use selection**. Uncheck **Only unresolved** to change an available reference or undo a choice. Repeated game selections merge into one filter. Keep the opponent allowlist, pins and title choices consistent.
3. A bullet marks a suggestion. Related names and stock fallback lists can include different layouts, surfaces and variants. Check direction and length yourself. Measured rival suggestions use the original class, tyre and numeric rules before applying the revised game, body and model filters. They do not guarantee the whole grid. Player eligibility still depends on your own car and setup.
4. Confirm a kit release to solve a replacement locally or **Remove pin** to allow automatic selection. A car never inherits another car's parts. Locally refined builds can be unavailable for a new page. **Check adapted page** runs validation and solves every fitted field. If a combination fails, review your choices or cancel. The manager does not widen limits or enable duplicates for you.
5. Review the changes and each solved event. **Export YAML** writes a new page folder outside the game and the source. **Save copy to Events** installs the separate source for normal review and enable. Both actions recheck the proposal. The copy gets new IDs and local prerequisites. Results start fresh. Existing playback and original files stay intact. Keep the same exported folder and IDs to share that variant.

This workflow covers editable retail YAML with one explicit circuit and lap count per round, six payout positions and up to 512 explicit references per page. It expands page defaults in the copy, so formatting and comments can differ. Unsupported YAML, loose playback JSON and stock .gtmod files cannot be adapted here.

## Play a YAML event

1. Close GT99 and choose **game.exe**. Check the folder shown. A game beside the manager takes priority over the last choice.
2. In **Events**, drop a YAML file or page folder, or use **Import YAML** to select a file or page.yaml. Start with **Samples/touring-cup/page.yaml** on GT2. Import checks the local content and copies the editable source into EVENTS. It leaves the game unchanged.
3. Open **Details**. Select a race to inspect the course, limits, payouts and each fitted rival. Enable the page when ready.
4. On stock 0.9.3, **Enable event** asks before changing game.exe. Cancel leaves the original in place. Approval backs up the verified original and applies **support/Events-0.9.3.gtmod** once, for everyone using this install. This is a manager package. Leave it in support. Stock Library accepts only car and track mods. The manager verifies the exact package and installs a small launch reader with the patch. No separate Player installation is needed.
5. Use **Play GT99** or start game.exe directly. Open **GT Mode → Go Race → Custom Events → Touring Cup**. GT99 uses normal career saves. Wait for the automatic refresh after exit or press F5 in the manager to see the last launch report in Details. Enabled means staged. ACTIVE in EVENTS/GT99LAB/status.txt confirms the reader accepted the event at launch.

**Championships** are in **Samples/championships/page.yaml**. Import the whole page, then choose **Custom Events → Cup Weekend → Hills Championship**. Score 13, 7 or 4 for the first three places in each round. Finish the two rounds to enter Finishers Sprint. Win the title to open Champions Cup, which uses stock scoring. The title pays 9,000 Cr. and awards a Mini on top of round payouts.

**Other examples** include Valley Run for a native sprint, Club Cup for page defaults, Club Ladder for a win gate and two-round title, Lightweight Classic for separate tyre and weight rules and optional refinement, and World Tour for GT1, GT3 and GT4 circuits. No silent track substitutions. Use standard debug grid and mixed fields on, if those settings are present.

## Edit and share

**Find IDs** searches the installed catalogue. Copy the ID of a car or circuit. Class labels and estimated body styles help narrow the list. The checks on the actual records run when compiling the page. A listed layout may lack the grid or driving data needed to race.

Open **Editor** on an installed source to review, copy or export it. Disable before replacing it. **Copy page** gives a separate folder and fresh event IDs, preserving links within the copy. **New ID** changes one event and redirects local dependants. If a dependant is already recorded it may also need a new ID. “Used” means the startup reader recorded an event definition, even if you never raced it.

The editor expands page defaults and regenerates numbered YAML. Comments, formatting and shared defaults are not reproduced. The native compiler compares the effective plans and retail options before opening. Unsupported fields are rejected. When replacing an installed source, the previous version goes to **EVENTS/.versions**. **Archive page** moves an entire disabled source there. To recover, close GT99 and import the backed-up page after moving any conflicting current source out of EVENTS. If interrupted, inspect .versions for the previous copy before retrying. Editing one page in multiple windows is discouraged. Save checks the original revision again.

For hand edits use **Source** on a single file or **Files** on a page. Edit the installed copy, save, press F5 and review before enabling. Changes to active YAML leave the approved version in place until disabled and enabled again. New YAML is discovered on refresh or manager startup. The game reads internal compiled JSON at launch. Share the YAML, never the generated zz-yaml files or receipts.

Keep the event ID and page folder stable for the same gameplay. The first accepted launch records the event definition. Changed gameplay, payout, rule order or fitted field under a used ID can conflict with history. Use a new ID for an intentional variant, update its numbered filename and any prerequisite references. Another installation can resolve a different automatic field. Pin important builds and check Details. Local refinements do not travel in YAML.

## YAML reference

Use UTF-8 version 1 and at most 256 KiB per file or whole page. Standalone .yaml or .yml uses its name as the page name. A folder contains page.yaml with shared values and numbered NN-key.yaml files with matching gtl-event-key IDs. Use plain ASCII names up to 24 characters for a page or 48 for a page member.

- The native Open event format accepts single with one race or series with 2–10 races here. Each race needs one installed course and 1–255 laps. A series needs title_bonus of 1–500000 credits. Optional prize takes one car on win or series_win. Use six descending or equal pays of 0–500000 each. part_tier is 0–5, default 0. Use retail.credits_only true without a tier or prize for a credit-only race.
- opponents.grid includes you and accepts 6, 8, 10, 12 or 16. Use level b/a/ic/ib/ia/s, apart true and two increasing pace_s endpoints from 1–999 seconds, up to two decimals. Omit retail.ai for game-selected rivals.
- **Player entry** uses entry.power_hp, weight_kg and year ranges, length_mm maximum, car_kind road/race, drivetrain FF/FR/MR/4WD, aspiration na/turbo, tires_max normal/sports, tuning none/racing_modification, cars, tags, not_tags or countries. Exact player tyres use retail.tires_exact without a tyre cap. The manager cannot guarantee an eligible garage.
- **Scoring** belongs at the top level of a series. For example, `points: [13, 7, 4]` scores by finishing position each round. Use 1 to grid-size integers from 0 to 999999, first positive, never increasing. A DNF or place past the list scores zero. Omit points for GT99's 8, 6, 4, 3, 2, 1. This is separate from round credit payouts and the title bonus.
- **Progress** accepts one prerequisite on a sprint or series. Under `retail`, set `requires_win: gtl-event-hills-cup` for first overall or `requires_finish: gtl-event-hills-cup` for any recorded final standing. Use the YAML ID of an earlier event on this page. For a series only the final result counts. An individual round, even a win, does not unlock it. Career records persist after restart. This does not resume a championship in progress.
- Stand-ins, weather rules, alternate locales, custom script code and modded track IDs remain unsupported.
- **Fitted AI** uses retail.ai with ps, kg or both. Each active range needs integer min, target and max in 1–99999. A missing dimension has no cap or scoring weight. The optional games and cars lists restrict the candidate set. class accepts base (default unconverted), road, factory, rally, race (factory or converted), rm (converted) or rm_base (unconverted eligible base). allow_duplicates defaults to false. seed breaks score ties. Pins use one-based rival slots and optionally the exact kit ID shown in Details.
- **Tyres** use normal, sports, hard, medium, soft or super_soft. An AI exact grade must have supporting measurements. AI tires_max sports means an explicitly verified sports kit. Hard-only Stage 2 rows cannot change compound. Paint choices are automatic where a verified mapping exists. Otherwise the game chooses its default.
- **Body** uses retail.body for entry or retail.ai.body for opponents. Set style to a label from Find IDs, with optional add and remove lists of complete model IDs. A player body rule expands to car IDs, so omit entry.cars when using it.

Example of the optional extension on an otherwise native event

~~~yaml
retail:
  tires_exact: sports
  ai:
    games: [gt2]
    class: rm
    ps: {min: 160, target: 230, max: 300}
    tires_exact: hard
    pins:
      - {slot: 1, car: gt2-n2pvn, kit: fit-66f3e3395159927a0d13bb87}
~~~

The samples use actual installed IDs from the test editions. Missing or changed content can prevent a match. Change the source explicitly. The reader allows six active pages, twelve events total and up to 128 JSON files, including external ones.

## Disk use and optional refinement

The manager reads OVol in place. Its 661,586-byte compressed reference contains GT99LAB numerical measurements, serials and signatures. Only matching installed data is eligible. There is no full catalogue bake. A changed car needing new calibration is unavailable for fitted selection. The optional check below measures combinations on verified models.

The review shows estimated additional space on your game drive for the current selection. First setup includes one verified original backup. Restore keeps it. Later changes reuse that backup. The manager rechecks free space before replacing the image.

For an already solvable, disabled Racing Hard field, choose **Details → select race → Refine grid**. Approve the check only if wanted. Allow **64 MiB** on the Windows temporary drive. GT99's evaluator needs an isolated executable, menu and disposable save directory. It reads installed volumes directly. Up to 15 verified models and three combinations each are checked. Only native measurements can enter the grid. Targets are never guaranteed. The test took about 11 seconds, peaked at 54.75 MiB of temporary files and kept a 1,262-byte numerical result under %LOCALAPPDATA%/GT99ModManager/measurements. Repeat checks can reuse this result. Removing the cache can change the next field or invalidate a local pin. Existing enabled playback stays in place.

## Earlier installs and recovery

Use **Mods → Add mod** for a stock car or track .gtmod and install in **Library → Mods → Mod file → Check mod → Install mod**. No event patch is required for that route.

The new scoring and championship gates require **event support 1.1.0**. Earlier manager 1.0 and verified GT99LAB RC8/9 installs may keep playing older content. To upgrade, close GT99, choose **Restore original**, then select the new page and approve **Enable event**. Keep EVENTS and your saves intact. No upgrade happens without consent. Existing JSON packs in EVENTS stay externally owned. Add compatible playback-ready JSON there or move it out with GT99 closed. Select it in Events to approve support on stock. Re-export older incomplete JSON in Studio. Earlier preview archives already in MODS retain their own IDs. Recreating one as YAML starts separate progress.

**Disable event** removes only matching managed playback. **Restore original** verifies the backup and restores game.exe. Events pause for all users. Enabling event support again can resume existing playback. Disable paused entries to withdraw them. None of this rolls back career rewards or progress.

Keep EVENTS/GT99LAB including game.093.original, receipts and progress-ids.txt. If a source disappears, put it back at the original location. Move edited or unknown playback JSON outside EVENTS with GT99 closed. Never delete history to bypass conflicts. A damaged reader can be restored with **Restore original**. For an unknown patch or damaged backup, use its matching installer or a known good backup. To remove the manager, disable managed pages, restore stock, remove the portable folder and optionally remove %LOCALAPPDATA%/GT99ModManager. Keep source files and backups.
