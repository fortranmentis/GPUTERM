# GpuTerm 1.4.3

## Highlights

- **System monitoring maintenance.** Split the Rust system monitor into command execution, Linux/Unix collectors, shared types, orchestration and tests. This release focuses on maintainability and regression coverage, not new metrics or platforms.
- **Broader monitoring UI coverage.** Add 12 regression tests for AI DASH and the CPU, memory, GPU and disk detail popovers.

## Fixes

- Separate collectors and parsers from polling and OS-specific command execution while retaining the existing monitoring interface.
- Cover quota refresh and error feedback, Claude status-line setup, usage history, loading and unavailable telemetry, pop-out and dismissal behavior, and the process-termination confirmation dialog.
- Update the English and Korean READMEs to describe the maintenance changes and distinguish stable tags from prereleases.

## Validation

- The frontend and Rust test suites, TypeScript production build, ESLint and Clippy are used to validate this release. GitHub CI also checks the declared minimum Rust version.
- The release workflow builds Windows NSIS EXE, Apple Silicon DMG, Debian DEB and Linux AppImage. The macOS bundle is ad-hoc signed from nested code outward; the final DMG is mounted and the enclosed bundle verified with `codesign --verify --deep --strict`.
- SHA-256 checksums and separately signed updater bundles are published alongside the installers.

## Notes

- No configuration migration or host setup changes are required by this release. Automated tests do not establish live SSH compatibility or behavior on every GPU and host combination.
- The DMG targets Apple Silicon. Ad-hoc code signing provides bundle integrity; it is not Developer ID signing or Apple notarization. The Windows installer does not carry a trusted publisher signature.
- Existing installations continue using the signed updater channel. DEB users install updates manually.

**Full changelog:** https://github.com/fortranmentis/GPUTERM/compare/v1.4.2...v1.4.3
