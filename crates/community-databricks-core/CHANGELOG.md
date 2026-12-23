# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.2](https://github.com/OffeneDatenmodellierung/databricks-rs/compare/community-databricks-core-v0.2.1...community-databricks-core-v0.2.2) - 2026-12-23

### Added

- *(core)* interactive browser sign-in (external-browser, authorization code + PKCE) ([#62](https://github.com/OffeneDatenmodellierung/databricks-rs/pull/62))

### Fixed

- *(ci)* release job waits out crates.io rate limits ([#58](https://github.com/OffeneDatenmodellierung/databricks-rs/pull/58))

## [0.2.1](https://github.com/OffeneDatenmodellierung/databricks-rs/compare/community-databricks-core-v0.2.0...community-databricks-core-v0.2.1) - 2026-12-05

### Added

- *(core)* Zerobus table-scoped tokens

## [0.2.0](https://github.com/OffeneDatenmodellierung/databricks-rs/compare/community-databricks-core-v0.1.1...community-databricks-core-v0.2.0) - 2026-10-22

### Fixed

- *(core)* [**breaking**] SDK-owned TransportError instead of reqwest::Error ([#40](https://github.com/OffeneDatenmodellierung/databricks-rs/pull/40))

## [0.1.1](https://github.com/OffeneDatenmodellierung/databricks-rs/compare/community-databricks-core-v0.1.0...community-databricks-core-v0.1.1) - 2026-09-27

### Other

- Go helpers: name lookups, SCIM helpers, SQL/files/DBFS/compute utilities (#14, #15, #17) ([#20](https://github.com/OffeneDatenmodellierung/databricks-rs/pull/20))
