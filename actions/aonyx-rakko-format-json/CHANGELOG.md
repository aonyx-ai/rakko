<!-- markdownlint-disable-file MD013 -->

# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog], and this project adheres to
[Semantic Versioning].

## [0.2.0] - 2026-12-17

### Changed

- Dropped the Node.js 14 minimum ([#815])
- Errors now distinguish missing Node.js from missing Prettier ([#815])
- Updated Prettier to 3.10.3 ([#815])
- Update `rakko` to 0.2.0 ([#817])
- Update `rakko-tool` to 0.2.0 ([#818])
- Update `aonyx-rakko-prettier` to 0.2.0 ([#840])

## [0.1.0] - 2026-11-15

### Added

- Add the `format-json` action, which checks `.json` and `.json5` files with prettier and rewrites them with `--fix` ([#646])

[keep a changelog]: https://keepachangelog.com/en/1.1.0/
[semantic versioning]: https://semver.org/spec/v2.0.0.html
[0.1.0]: https://github.com/aonyx-ai/rakko/releases/tag/aonyx-rakko-format-json@0.1.0
[#646]: https://github.com/aonyx-ai/rakko/pull/646
[0.2.0]: https://github.com/aonyx-ai/rakko/releases/tag/aonyx-rakko-format-json@0.2.0
[#815]: https://github.com/aonyx-ai/rakko/pull/815
[#817]: https://github.com/aonyx-ai/rakko/pull/817
[#818]: https://github.com/aonyx-ai/rakko/pull/818
[#840]: https://github.com/aonyx-ai/rakko/pull/840
