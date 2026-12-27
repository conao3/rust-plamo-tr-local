<p align="center"><img src="docs/assets/banner.png" alt="plamo-tr-local: Translate text from the command line with PLaMo 3 Translate running on your machine" width="880"></p>
<p align="center"><strong>Translate text from the command line with PLaMo 3 Translate running on your machine</strong></p>
<p align="center"><a href="https://github.com/conao3/rust-plamo-tr-local/actions/workflows/ci.yml"><img src="https://github.com/conao3/rust-plamo-tr-local/actions/workflows/ci.yml/badge.svg?branch=master" alt="CI"></a> <a href="LICENSE"><img src="https://img.shields.io/github/license/conao3/rust-plamo-tr-local" alt="License: Apache-2.0"></a> <a href="https://github.com/conao3/rust-plamo-tr-local/stargazers"><img src="https://img.shields.io/github/stars/conao3/rust-plamo-tr-local?style=flat" alt="GitHub stars"></a></p>
<p align="center"><a href="#quick-start">Quick start</a> | <a href="#usage">Usage</a> | <a href="#documentation">Documentation</a> | <a href="#license">License</a></p>
<h1>plamo-tr-local</h1>

Translating private notes, internal documentation, or draft messages with hosted translation APIs sends text over the network and depends on external accounts. `plamo-tr-local` runs Preferred Networks' PLaMo 3 Translate directly on your machine using `llama.cpp`. The first run downloads the `2b` GGUF model (1.81 GB) from Hugging Face, and every translation after that runs locally in your terminal.

## Quick start

Install with Nix (recommended for zero local build setup):

```bash
# Run once (CPU)
nix run github:conao3/rust-plamo-tr-local -- --help

# Install into your profile (CPU)
nix profile install github:conao3/rust-plamo-tr-local

# Install with Vulkan GPU acceleration
nix profile install github:conao3/rust-plamo-tr-local#vulkan
```

Install from Git with Cargo (compiles `llama.cpp`; requires CMake, a C++ compiler, and `libclang`):

```bash
cargo install --git https://github.com/conao3/rust-plamo-tr-local
```

## Usage

Run translations directly from arguments or pipe text through standard input:

```bash
# Translate Japanese text to English
plamo-tr-local --from ja --to en "ローカル環境で動作する翻訳ツールです。"
# => A translation tool that runs in a local environment.

# Translate English text piped via stdin
echo "All inference happens on your machine." | plamo-tr-local --from en --to ja
# => すべての推論はあなたのマシン上で行われます。
```

### Key capabilities

- **Local PLaMo 3 Translate inference**: Executes the `2b` GGUF model (1.81 GB) on-device through `llama.cpp`.
- **Automatic first-run model fetch**: Downloads the GGUF weights from Hugging Face on first invocation and caches them locally.
- **CPU and Vulkan GPU builds**: Provides ready-to-use Nix targets for both CPU execution and `#vulkan` GPU acceleration.
- **Unix pipeline friendly**: Accepts direct arguments and standard input for scripts, editors, and shell workflows.

## Documentation

- [docs/reference.md](docs/reference.md): CLI options, language codes, model cache locations, and build configuration.

## License

The `plamo-tr-local` source code is licensed under the [Apache License, Version 2.0](LICENSE) (copyright `conao3`). PLaMo 3 Translate model weights are provided by Preferred Networks under the PLaMo Community License.
