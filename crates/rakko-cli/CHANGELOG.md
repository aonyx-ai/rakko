<!-- markdownlint-disable-file MD013 -->

# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog], and this project adheres to
[Semantic Versioning].

## [0.2.0] - 2026-12-15

### Changed

- Toolchain mismatches now block only the affected actions ([#815])
- `doctor` no longer requires a stable Rust pin by default ([#815])
- Update `rakko` to 0.2.0 ([#817])
- Update `rakko-tool` to 0.2.0 ([#818])

## [0.1.0] - 2026-11-15

### Added

- Add `builder()`, which mounts actions, bundles, groups, and commands and runs them as a command line with `doctor` ([#646])

[keep a changelog]: https://keepachangelog.com/en/1.1.0/
[semantic versioning]: https://semver.org/spec/v2.0.0.html
[0.1.0]: https://github.com/aonyx-ai/rakko/releases/tag/rakko-cli@0.1.0
[#646]: https://github.com/aonyx-ai/rakko/pull/646
[0.2.0]: https://github.com/aonyx-ai/rakko/releases/tag/rakko-cli@0.2.0
[#815]: https://github.com/aonyx-ai/rakko/pull/815
[#817]: https://github.com/aonyx-ai/rakko/pull/817
[#818]: https://github.com/aonyx-ai/rakko/pull/818
