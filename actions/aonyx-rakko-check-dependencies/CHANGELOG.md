<!-- markdownlint-disable-file MD013 -->

# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog], and this project adheres to
[Semantic Versioning].

## [0.2.0] - 2026-12-16

### Changed

- Dropped the Rust 1.85 minimum ([#815])
- Separate error types for Cargo and cargo-deny lookup failures ([#815])
- Updated cargo-deny to 0.22.3 ([#815])
- Update `rakko` to 0.2.0 ([#817])
- Update `rakko-tool` to 0.2.0 ([#818])
- Update `aonyx-rakko-cargo` to 0.2.0 ([#823])

## [0.1.0] - 2026-11-15

### Added

- Add the `check-dependencies` action, which runs the bans, licenses, and sources checks of cargo-deny in every workspace ([#646])

[keep a changelog]: https://keepachangelog.com/en/1.1.0/
[semantic versioning]: https://semver.org/spec/v2.0.0.html
[0.1.0]: https://github.com/aonyx-ai/rakko/releases/tag/aonyx-rakko-check-dependencies@0.1.0
[#646]: https://github.com/aonyx-ai/rakko/pull/646
[0.2.0]: https://github.com/aonyx-ai/rakko/releases/tag/aonyx-rakko-check-dependencies@0.2.0
[#815]: https://github.com/aonyx-ai/rakko/pull/815
[#817]: https://github.com/aonyx-ai/rakko/pull/817
[#818]: https://github.com/aonyx-ai/rakko/pull/818
[#823]: https://github.com/aonyx-ai/rakko/pull/823
