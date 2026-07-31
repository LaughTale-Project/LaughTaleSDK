# Contributing to LaughTaleSDK

## Before opening a pull request

1. Keep changes focused and include tests for behaviour that can run outside OPPW4.
2. On Windows x64, run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`.
3. For hook, FFI, overlay, RDB, or LINKDATA changes, validate the release package in a clean game copy.
4. State the tested OPPW4 build and loader version in the pull request.

## Hooking and memory safety

Never patch an address based on a fixed offset alone. Use a versioned signature, reread it before
writing, fail closed when validation fails, and retain the original path whenever possible. Do not
commit copyrighted game assets, player saves, logs, or executable files.

## Reporting changes

Describe the user-visible effect, compatibility impact, and rollback path. Include `ltsdk2.log`
snippets only after removing personal paths and unrelated information.
