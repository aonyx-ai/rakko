<!-- markdownlint-disable-file MD013 -->

# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog], and this project adheres to
[Semantic Versioning].

## [0.2.0] - 2026-12-15

### Added

- Actions can select Rust by the manifest’s `rust-version` ([#815])

### Changed

- `Cargo::resolve` now takes the calling action and an optional Rust version ([#815])
- Update `rakko` to 0.2.0 ([#817])
- Update `rakko-tool` to 0.2.0 ([#818])

### Removed

- Removed `Cargo::requirement` and `Toolchain::resolve_requirement` ([#815])

### Fixed

- Fixed unnecessary rebuilds when switching between Cargo and Rakko ([#815])

## [0.1.0] - 2026-11-15

### Added

- Add `Cargo` to find the workspace roots of a project and run cargo there, and `CargoReport` to read its JSON diagnostics ([#646])

[keep a changelog]: https://keepachangelog.com/en/1.1.0/
[semantic versioning]: https://semver.org/spec/v2.0.0.html
[0.1.0]: https://github.com/aonyx-ai/rakko/releases/tag/aonyx-rakko-cargo@0.1.0
[#646]: https://github.com/aonyx-ai/rakko/pull/646
[0.2.0]: https://github.com/aonyx-ai/rakko/releases/tag/aonyx-rakko-cargo@0.2.0
[#815]: https://github.com/aonyx-ai/rakko/pull/815
[#817]: https://github.com/aonyx-ai/rakko/pull/817
[#818]: https://github.com/aonyx-ai/rakko/pull/818
