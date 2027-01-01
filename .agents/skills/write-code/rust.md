# Rust

Size and complexity limits differ between projects, so take those from the repository.

- Prefer `let ... else`, `match` and `?` over chains such as `.ok().filter().map().unwrap_or_else()`.
- Parse, don't validate: a type with a private field and a fallible constructor. Deserialize through that constructor too.
- Make wrong states impossible to write: an `enum` instead of a `bool` plus an `Option`, and `Option` instead of a magic value.
- Return useful errors as enums, one per boundary. Panics are for programming mistakes, never for input or the environment.
- Keep decisions apart from I/O, and pass the time in.
- Follow the Rust API Guidelines for names: `as_` borrows, `to_` copies, `into_` consumes, and getters have no `get_`.
- `cargo fmt` settles formatting. Clippy runs with warnings as errors. A local exception states its reason.
- Explain lifetimes, macros and other syntax that few languages share when they first appear in a pull request.
