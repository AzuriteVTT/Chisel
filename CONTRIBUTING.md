# Contributing to Chisel

- [Development](#development)
    - [Formatting Convention](#formatting-convention)

## Development

```sh
cargo build
cargo test
```

### Architecture

See [`ARCHITECTURE.md`](ARCHITECTURE.md) for information on the prospectives of Chisel.

### Formatting Convention

This project prefers formatting with the **nightly** `rustfmt` toolchain.

`rustfmt.toml` enables several unstable formatting options (such as
`group_imports`, `imports_granularity`, `wrap_comments`, and
`format_code_in_doc_comments`) that only take effect on nightly. Running the
stable formatter does not fail, but it silently ignores those options and
prints a warning for each one, so the result will not match the intended style.

Format with nightly:

```sh
cargo +nightly fmt
```

Nightly is only required for formatting. Building and testing should continue
to use the (default) stable toolchain.

If you do not have nightly installed:

```sh
rustup toolchain install nightly
```

To verify formatting without modifying files:

```sh
cargo +nightly fmt --check
```

> [!note] Stable-only Environments
> If you must stay on stable, remove the unstable options from `rustfmt.toml`
> and keep only the stable ones (`max_width`, `use_field_init_shorthand`,
> `use_try_shorthand`, `match_block_trailing_comma`). Doing so loses import
> grouping, comment wrapping, and single-line `fn` bodies.
