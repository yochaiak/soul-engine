# Build a first client

Get the 0.3.1 source archive from the [official release](https://github.com/yochaiak/soul-engine/releases/tag/v0.3.1) and [verify it](../RELEASE.md#verify-the-031-source-and-wasm). Extract it into an empty directory and start at the extracted `soul-engine` root.

You need Rust, Cargo and a host linker already installed. The following commands work with the network disconnected and use directories inside the extracted source tree.

```sh
cargo run --offline --locked --manifest-path examples/embed/Cargo.toml
```

The [consumer](../examples/embed/src/main.rs) receives four points, reports `13/9` and creates a second, empty learner. The second learner observes one switch setting and refuses a duplicate. It can replay the observed value. It withholds the next value because two consistent explanations could still disagree. Change the last point from `(6, 5)` to `(6, 6)` in a scratch copy to exercise the deliberately strict fixture assertion. An application should handle the error instead of assuming the fixture is valid.

## Prefer a shell?

Use an empty `target/local` directory for the standalone command.

```sh
cargo install --locked --offline --path cli --root ./target/local
./target/local/bin/soul discover 1 -2 < examples/quadratic.txt
./target/local/bin/soul discover < examples/refusal.txt
```

The last command is meant to exit with code 1 and print `observation refused: Inconsistent`. Do not pipe the refused result to a downstream calculation. For a successful persistent session, try the following.

```sh
printf 'size\nobserve 0 1\npredict\n' | ./target/local/bin/soul
```

Read the first number as the byte size of this Engine instance. Read the next line as acceptance. The final line gives rank and the 128 labels in setting order. A question mark means the evidence does not fix that light.

## Embed or extend

Copy the release source into your project and adjust the [path dependency](../examples/embed/Cargo.toml). Generate local API pages with `cargo doc --workspace --no-deps --locked --offline` and open `target/doc/soul_runtime/index.html`. Connect each observation stream to its own Engine. Keep authorization, input parsing, timeouts and receipt storage in the host. Follow the [bounds and failure table](API.md), [Wasm contract](../contracts/wasm-1.md) and [compatibility rules](../COMPATIBILITY.md) when changing adapters.

## After your first run

A clear report of a failed step helps the next person. [Share a reproduction](../CONTRIBUTING.md) or [support independent maintenance on GitHub](https://github.com/sponsors/yochaiak). All examples are available without sponsorship.
