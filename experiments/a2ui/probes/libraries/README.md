# Other A2UI 1.0 libraries

`cargo run --release --locked` feeds the same hostile surfaces, and the
`createSurface` example of SPEC section 6, to the prototype, to six published
libraries and to `src/adapter.rs`, the code adopting `a2ui-rs` would take.
Each case runs in its own process with a 20 second limit. Run it under
`ulimit -c 0 -v 6000000`: one library otherwise takes all memory before it
crashes. Needs Rust 1.97.
