# Build a first client

Start at the Engine root. You need Rust, Cargo and a host linker already installed. This path works with the network disconnected. It never writes into your system executable directory.

```sh
cargo run --offline --locked --manifest-path examples/embed/Cargo.toml
```

The [consumer](../examples/embed/src/main.rs) receives four points, reports `13/9` and creates a second, empty learner. The second learner observes one switch setting and refuses a duplicate. It can replay the observed value. It withholds the next value because two consistent explanations could still disagree. Change the last point from `(6, 5)` to `(6, 6)` in a scratch copy to exercise the deliberately strict fixture assertion. An application should handle the error instead of assuming the fixture is valid.

## Prefer a shell?

```sh
cargo build --release --locked --offline -p soul-cli
target/release/soul discover 1 -2 < examples/quadratic.txt
target/release/soul discover < examples/refusal.txt
```

The last command is meant to exit with code 1 and print `observation refused: Inconsistent`. Do not pipe the refused result to a downstream calculation. For a successful persistent session, try the following.

```sh
printf 'size\nobserve 0 1\npredict\n' | target/release/soul
```

Read the first number as the byte size of this Engine instance. Read the next line as acceptance. The final line gives rank and the 128 labels in setting order. A question mark means the evidence does not fix that light.

## Embed or extend

Copy the release source into your project and adjust the [path dependency](../examples/embed/Cargo.toml). Generate local API pages with `cargo doc --workspace --no-deps --locked --offline` and open `target/doc/soul_runtime/index.html`. Connect each observation stream to its own Engine. Keep authorization, input parsing, timeouts and receipt storage in the host. Follow the [bounds and failure table](API.md), [Wasm contract](../contracts/wasm-1.md) and [compatibility rules](../COMPATIBILITY.md) when changing adapters.

## After your first run

A clear report of a failed step helps the next person. [Share a reproduction](../CONTRIBUTING.md) or [support independent maintenance on GitHub](https://github.com/sponsors/yochaiak). All examples are available without sponsorship.
