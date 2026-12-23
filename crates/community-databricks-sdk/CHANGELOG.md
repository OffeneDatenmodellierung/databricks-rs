# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.6](https://github.com/OffeneDatenmodellierung/databricks-rs/compare/community-databricks-sdk-v0.1.5...community-databricks-sdk-v0.1.6) - 2026-12-23

### Added

- *(core)* interactive browser sign-in (external-browser, authorization code + PKCE) ([#62](https://github.com/OffeneDatenmodellierung/databricks-rs/pull/62))

### Fixed

- *(ci)* release job waits out crates.io rate limits ([#58](https://github.com/OffeneDatenmodellierung/databricks-rs/pull/58))

### Other

- regenerate from databricks-sdk-go v0.213.0 ([#61](https://github.com/OffeneDatenmodellierung/databricks-rs/pull/61))

## [0.1.5](https://github.com/OffeneDatenmodellierung/databricks-rs/compare/community-databricks-sdk-v0.1.4...community-databricks-sdk-v0.1.5) - 2026-12-05

### Other

- databricks-sdk-go v0.204.0 (OpenAPI 53e4c6273d2874b13429a178dbbc57b5aac59fbb) ([#54](https://github.com/OffeneDatenmodellierung/databricks-rs/pull/54))

## [0.1.4](https://github.com/OffeneDatenmodellierung/databricks-rs/compare/community-databricks-sdk-v0.1.3...community-databricks-sdk-v0.1.4) - 2026-11-26

### Fixed

- *(ci)* publish-new-crates only publishes never-published crates ([#52](https://github.com/OffeneDatenmodellierung/databricks-rs/pull/52))

## [0.1.3](https://github.com/OffeneDatenmodellierung/databricks-rs/compare/community-databricks-sdk-v0.1.2...community-databricks-sdk-v0.1.3) - 2026-11-03

### Other

- databricks-sdk-go v0.191.1 (OpenAPI 1ffcd5d95ca7d798ee643728874f25352e976aaf) ([#45](https://github.com/OffeneDatenmodellierung/databricks-rs/pull/45))
- databricks-sdk-go v0.199.0 (OpenAPI e13a7b6206adbdb6c4008e2a58b7cc785e32cb1c) ([#48](https://github.com/OffeneDatenmodellierung/databricks-rs/pull/48)): new `computemigrations`, `genieagents`, `lakewatch` and `softwareartifacts` features
- databricks-sdk-go v0.202.0 (OpenAPI 874d8f1733df5029f169c35ed088d2f081eb6687) ([#50](https://github.com/OffeneDatenmodellierung/databricks-rs/pull/50)): new `statementexecutionv2` feature

## [0.1.2](https://github.com/OffeneDatenmodellierung/databricks-rs/compare/community-databricks-sdk-v0.1.1...community-databricks-sdk-v0.1.2) - 2026-10-21

### Other

- regenerate from databricks-sdk-go v0.188.0 ([#33](https://github.com/OffeneDatenmodellierung/databricks-rs/pull/33))

## [0.1.1](https://github.com/OffeneDatenmodellierung/databricks-rs/compare/community-databricks-sdk-v0.1.0...community-databricks-sdk-v0.1.1) - 2026-09-27

### Other

- Wait on pending clusters and stop on empty DBFS reads ([#21](https://github.com/OffeneDatenmodellierung/databricks-rs/pull/21))
- Go helpers: name lookups, SCIM helpers, SQL/files/DBFS/compute utilities (#14, #15, #17) ([#20](https://github.com/OffeneDatenmodellierung/databricks-rs/pull/20))
