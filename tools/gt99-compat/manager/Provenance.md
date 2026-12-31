# Licensing and provenance · 0.3.0-rc.1

The author dedicates the original GT99 Mod Manager work and the author's own GT99LAB contributions included here to the public domain under **CC0 1.0 Universal**, to the extent the author holds those rights. The source repository includes the full text in LICENSE. The portable archive includes it in Notices/CC0-1.0.txt. This is an unsigned community project.

## Sources

- **OpenGTLegacy** at dae546d700e459fc0fb9b0e0d51baee0a1c46ec5 supplies the CC0 compiler and OVol source, record definitions, archive support and the four-line Open League configuration. Its CC0 dedication is preserved unchanged. Local work includes standalone event parsing, the event-pack bridge, grid validation and the Windows interface.
- **GT99LAB** at 894f2188f79f6e1c3a42be18dc18aea932e6b1f0 is the origin of the owner's reader, assembly modules, calibration and adapter work. The standalone project maintains a startup-only reader including championship support. No separate Player installer is included. These commit IDs record provenance only. Builds use the local source tree.
- **GT99 Mod Manager.exe** is the Windows Forms application. **support/gt99-compat.exe** is the compiler, compatibility checker and measured solver. The optional evaluator uses a guarded profile built locally against a verified original.
- **support/Events-0.9.3.gtmod** contains the versioned manager manifest, guarded replacement definitions, hooks and dedicated launch reader. Its expected SHA-256 is 680752bb3c73b155f2f4830a51ee1c15388f9314b921c2e6dedb015464b6c721. Generation requires the maintainer's local unmodified Windows 0.9.3 executable. Neither the original nor a patched retail game executable is included.
- **support/measurements.zst** compresses the six pinned benchmark inputs. They hold measured build combinations, serials, content IDs, calibration, numerical specifications, paint and race modification mappings and hashes. The adapter contains class and body labels and related-name suggestions. Examples are hand-authored YAML referencing local content. The package does not include OVol archives, ROMs, meshes, textures, recordings, music, user profiles or saves.

## Other rights and notices

CC0 applies only to rights the respective contributors can dedicate. It does not grant rights to third-party games, artwork, audio, marks, underlying content, names or identifiers. It does not imply publisher approval. References and measured facts are included for interoperability. Review any third-party claims in identifiers, derived tables and version-specific patch material before distribution.

The build preserves dependency notices in Notices/Dependencies.txt, including build tools, and Rust standard-library notices in Rust-library.html. Third-party components retain their own terms. The adapter links the Microsoft C runtime statically. Confirm the distributor's applicable Visual Studio redistribution terms. Windows and .NET Framework are provided by the host.

Manifest.json records the size and SHA-256 of every other file. The separate ZIP checksum covers the entire archive. Compare with a trusted value. A hash does not authenticate the publisher.
