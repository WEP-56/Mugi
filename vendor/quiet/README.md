# Quiet in Mugi

Source [s1dashu/quiet-md at 53223f9](https://github.com/s1dashu/quiet-md/tree/53223f99655f933ed3cc3a8d4d4a257110d41bd7), version 0.2.16. Copyright (c) 2026 s1dashu. Keep the original [MIT license](LICENSE) and copyright when redistributing.

Mugi uses the GPUI Editor directly. The library entry point in src/lib.rs replaces Quiet's binary startup. src/mugi.rs adapts creation, file formats, quoting, theme, language and key bindings. Mugi owns file writes, website associations and window lifecycle. Upstream workspace modules referenced by editor menus remain in the source tree. Mugi does not run the standalone startup sequence.

The root Cargo.toml selects the patched GPUI crates for a single compatible entity and window system. The core's settings directory uses the active notes directory. The server deployment payload and standalone application resources are not built.

[THIRD_PARTY.md](THIRD_PARTY.md) is the upstream inventory and includes components of the standalone app. Mugi replaces Nucleo SVGs in both icon sets with [Lucide](https://github.com/lucide-icons/lucide) from lucide-static 0.544.0. See LICENSE-Lucide.txt. Retain [Quiet notices](../../docs/Quiet-NOTICES.txt) and [Quiet MIT license](../../docs/LICENSE-Quiet.txt) in binary distributions.
