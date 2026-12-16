<!-- markdownlint-disable-file MD013 -->

# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog], and this project adheres to
[Semantic Versioning].

## [0.2.0] - 2026-12-16

### Changed

- Updated Prettier to 3.10.3 ([#815])
- `Prettier::resolve` now requires the calling action ([#815])
- Update `rakko` to 0.2.0 ([#817])
- Update `rakko-tool` to 0.2.0 ([#818])

### Removed

- `Prettier::TOOLS` replaces `Prettier::requirement()` ([#815])

## [0.1.0] - 2026-11-15

### Added

- Add `Prettier`, which runs prettier on the files of a `Filter` to report or rewrite them and reads its problems ([#646])

[keep a changelog]: https://keepachangelog.com/en/1.1.0/
[semantic versioning]: https://semver.org/spec/v2.0.0.html
[0.1.0]: https://github.com/aonyx-ai/rakko/releases/tag/aonyx-rakko-prettier@0.1.0
[#646]: https://github.com/aonyx-ai/rakko/pull/646
[0.2.0]: https://github.com/aonyx-ai/rakko/releases/tag/aonyx-rakko-prettier@0.2.0
[#815]: https://github.com/aonyx-ai/rakko/pull/815
[#817]: https://github.com/aonyx-ai/rakko/pull/817
[#818]: https://github.com/aonyx-ai/rakko/pull/818
