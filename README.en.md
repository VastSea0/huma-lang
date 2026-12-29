# Hüma Programming Language

Hüma is being engineered as a modern general-purpose language foundation that
preserves Turkish grammar. Its current priority is not AI or any other domain
library; it is the correct, fast, secure, and versioned language/runtime base
needed to support a broad library ecosystem later.

The networking, file, and SQLite adapters currently in this repository are
experimental verification material and do not constrain the core architecture.
The canonical direction and release gates are defined in the [Engineering
Constitution](docs/MUHENDISLIK_ANAYASASI.md) (Turkish).

[Türkçe README](README.md)

## Verified status

| Component | Status | Verified scope |
|---|---|---|
| Interpreter | Canonical execution path | Functions, recursion, classes, lists/maps, modules, loops (incl. `her ... için`), `dene/yakala`, bundled libraries |
| Bytecode VM | `.hbc v5` subset | Functions, closures, classes/objects, indexed assignment, natural list append/remove, loops (incl. `her ... için`, `devam`, `kır`) and `dene/yakala`; parity is measured by the `tests/golden` corpus. Module loading (`yükle`) is not compiled yet (explicit compile error) |
| Cranelift AOT | Experimental numeric subset | Numeric expressions and supported control flow; strings, modules, and classes fail explicitly |
| LSP | Basic tooling | Parser diagnostics, completion, hover, go-to-definition, document symbols, find references, and clean exit (`crates/huma-lsp/tests/lsp_oturumu.rs`) |
| HMI | Versioned out-of-process boundary | Signature/effect/error catalog, API compatibility checks, framed limits, and timeout termination |
| Heap/isolate | Generational cycle collector | Stable `Gc` handles, a young generation with a write barrier, major cycle collection, and unshared isolate heaps |
| Domain adapters | Experimental / optional | Capability-gated file, net, process, SQLite, and HMI adapters; experimental GUI and AI/NLP packages have been removed from the workspace |

Here, “verified” means that covered behavior is regression-tested and errors
are not silently converted into plausible output. Hüma does not yet provide a
static type system, a complete native backend, an operating-system sandbox, or
production-scale performance guarantees.

## Build and verify

For signed release tags on Linux x86_64 and macOS arm64, `install.sh` installs
to `~/.local/bin/huma` and verifies SHA-256 and Ed25519 signatures before
installing. To build from source, the Rust workspace is pinned to Rust 1.94.1
through `rust-toolchain.toml`.

```bash
git clone https://github.com/VastSea0/huma-lang.git
cd huma-lang
cargo build --release --locked
./target/release/huma --version

cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
cargo audit
cargo run --locked -p huma-cli -- test tests
cargo run --locked -p huma-cli -- test examples --izin veritabanı
cargo run --locked -p huma-cli -- kontrol examples
cargo run --locked -p huma-cli -- biçimle --kontrol examples
```

## Example

Standalone `.hb` files, inline snippets, and the multiline REPL run directly
with external capabilities denied by default:

```bash
huma hello.hb
huma -e '"Hello, Hüma!"'\''ı yazdır'
huma repl
huma kontrol hello.hb
huma biçimle hello.hb
```

For a managed package project:

```bash
huma package new fibonacci_app
cd fibonacci_app
```

Edit the generated entry file with the following program:

```huma
fibonacci fonksiyon olsun n alsın {
    n <= 1 ise { n'i döndür }
    (fibonacci(n - 1) + fibonacci(n - 2))'yi döndür
}

i = 0'dan 9'a kadar {
    "fib(" + i + ") = " + fibonacci(i)'yi yazdır
}
```

```bash
huma package run start
```

The interpreter is the default full-language backend. VM and AOT compilation reject unsupported constructs instead of producing placeholder values.

## Turkish-inspired grammar

Hüma uses Turkish control words and accepts a defined set of case-suffix forms
after an apostrophe. Unknown suffixes are syntax errors. For names whose
pronunciation can be derived from spelling, the lexer also checks vowel harmony,
buffer consonants, and voiceless-consonant assimilation. See the Turkish
[Language Specification](docs/DIL_TANIMI.md) and canonical
[EBNF](docs/DIL_GRAMERI.ebnf).

## Security boundary

External capabilities are denied by default and granted individually, for
example `--izin dosya-okuma` or `--izin ağ-istemci`. File writing, network
servers, processes, FFI, and databases are separate capabilities.
`--tüm-izinler` is only for trusted code and is not an operating-system sandbox.
Native libraries use the out-of-process [HMI](docs/HMI.md) by default. The
narrow in-process FFI is available only with the additional
`--güvenilir-süreç-içi-ffi` opt-in.

## Library policy

Domain libraries, including AI, will become stable only after the core/runtime
contracts are complete. GUI, networking, SQL, tensors, and other domains must
live in separate capability-aware adapters and packages, not in the language
core. The website lives under `www/site/` (Next.js) and is verified in CI.

## Documentation

- [Language Specification](docs/DIL_TANIMI.md)
- [Canonical EBNF](docs/DIL_GRAMERI.ebnf)
- [Bytecode Container Specification](docs/BYTECODE_BICIMI.md)
- [Libraries](KUTUPHANELER.md)
- [Package Security](docs/PAKET_GUVENLIGI.md)
- [HMI v1](docs/HMI.md)
- [API and Compatibility Policy](docs/API_STABILITE_POLITIKASI.md) (Turkish)
- [Performance and Memory Measurement](docs/PERFORMANS.md)
- [Cross-Language Benchmark](docs/KARSILASTIRMALI_BENCHMARK.md)
- [Status and Roadmap](docs/DURUM_VE_YOL_HARITASI.md)
- [Engineering Constitution](docs/MUHENDISLIK_ANAYASASI.md) (Turkish)
- [Changelog](CHANGELOG.md)

## License

MIT
