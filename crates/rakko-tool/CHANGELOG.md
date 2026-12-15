<!-- markdownlint-disable-file MD013 -->

# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog], and this project adheres to
[Semantic Versioning].

## [0.2.0] - 2026-12-15

### Added

- Added separate lookups for action tools and project toolchains ([#815])

### Changed

- Tool and toolchain lookup failures now have distinct error types ([#815])
- Update `rakko` to 0.2.0 ([#817])

### Removed

- `bundled_tools!` replaces `MiseFile` and `PinnedPlatforms` ([#815])

## [0.1.0] - 2026-11-15

### Added

- Add `Tool` to resolve a tool requirement through mise, `Launch` to run the tool, and `MiseFile` to read embedded pins ([#646])

[keep a changelog]: https://keepachangelog.com/en/1.1.0/
[semantic versioning]: https://semver.org/spec/v2.0.0.html
[0.1.0]: https://github.com/aonyx-ai/rakko/releases/tag/rakko-tool@0.1.0
[#646]: https://github.com/aonyx-ai/rakko/pull/646
[0.2.0]: https://github.com/aonyx-ai/rakko/releases/tag/rakko-tool@0.2.0
[#815]: https://github.com/aonyx-ai/rakko/pull/815
[#817]: https://github.com/aonyx-ai/rakko/pull/817
