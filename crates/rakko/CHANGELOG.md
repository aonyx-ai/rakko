<!-- markdownlint-disable-file MD013 -->

# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog], and this project adheres to
[Semantic Versioning].

## [0.2.0] - 2026-12-15

### Added

- Actions can declare toolchain requirements separately from tools ([#815])
- Actions can declare tools directly in `mise.rakko.toml` ([#815])

### Changed

- `Action::tools` now includes helper crates’ tools by default ([#815])

### Removed

- Removed the `ToolRequirement` builder ([#815])

## [0.1.0] - 2026-11-15

### Added

- Add the `Action` and `Group` traits, `Bundle`, and the argument, context, access, finding, outcome, and tool types ([#646])

[keep a changelog]: https://keepachangelog.com/en/1.1.0/
[semantic versioning]: https://semver.org/spec/v2.0.0.html
[0.1.0]: https://github.com/aonyx-ai/rakko/releases/tag/rakko@0.1.0
[#646]: https://github.com/aonyx-ai/rakko/pull/646
[0.2.0]: https://github.com/aonyx-ai/rakko/releases/tag/rakko@0.2.0
[#815]: https://github.com/aonyx-ai/rakko/pull/815
