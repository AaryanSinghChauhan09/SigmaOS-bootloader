# Changelog

## Unreleased

- Return a typed error for unknown bootloader backends instead of panicking.
- Expose kernel-entry add/remove and default-selection operations through the CLI.
- Validate kernel paths, versions, and default IDs before writing bootloader configuration.
- Remove only the exact matching kernel entry instead of every entry containing its version text.
- Make the CLI report failed operations with a non-zero exit status.
