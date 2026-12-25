<p align="center">
  <img src="docs/assets/banner.png" alt="plamo-tr-local: Translate text from the command line with PLaMo 3 Translate running on your machine" width="880">
</p>

<p align="center"><strong>Translate text from the command line with PLaMo 3 Translate running on your machine</strong></p>

<p align="center">
  <a href="https://github.com/conao3/rust-plamo-tr-local/actions/workflows/ci.yml"><img src="https://github.com/conao3/rust-plamo-tr-local/actions/workflows/ci.yml/badge.svg?branch=master" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/conao3/rust-plamo-tr-local" alt="License: Apache-2.0"></a>
  <a href="https://github.com/conao3/rust-plamo-tr-local/stargazers"><img src="https://img.shields.io/github/stars/conao3/rust-plamo-tr-local?style=flat" alt="GitHub stars"></a>
</p>

<p align="center">
  <a href="#install">Install</a> |
  <a href="#usage">Usage</a> |
  <a href="#commands">Commands</a> |
  <a href="#models">Models</a> |
  <a href="#license">License</a> |
  <a href="#development">Development</a>
</p>

# plamo-tr-local

`plamo-tr-local` translates text in your terminal with [PLaMo 3 Translate](https://huggingface.co/pfnet/plamo-3-translate-2b), the translation model by Preferred Networks. It runs the model on your own machine through [llama.cpp](https://github.com/ggml-org/llama.cpp).

- **Your text stays on your machine.** You need no account and no API key.
- **It follows the AWS CLI grammar.** You get `<command> <subcommand>` with named parameters, JSON output, and `--output text` or `--output table`.
- **It fits a shell pipeline.** Pipe text in and pick the translation out of the JSON with `jq`.
- **You pick the model size.** Choose from `0.8b` to `31b`. On the first run, `plamo-tr-local` downloads the model from Hugging Face into your cache directory.

Built with PLaMo.

> [!NOTE]
> `plamo-tr-local` is an unofficial tool and has no affiliation with Preferred Networks. Preferred Networks distributes the model under the [PLaMo Community License](https://plamo.preferredai.jp/info/plamo-community-license-en); see [License](#license).

## Install

Run it with Nix, or install it into your profile:

```console
$ nix run github:conao3/rust-plamo-tr-local -- text translate-text --text 今日はいい天気ですね。
$ nix profile install github:conao3/rust-plamo-tr-local
```

Or build it with Cargo. Cargo compiles llama.cpp along the way, so you need CMake, a C++ compiler, and libclang:

```console
$ cargo install --git https://github.com/conao3/rust-plamo-tr-local
```

To run the model on a GPU through Vulkan, install the `vulkan` package of the flake, or build with the `vulkan` feature (Cargo then also needs the Vulkan headers, the Vulkan loader, and `glslc` from shaderc):

```console
$ nix profile install github:conao3/rust-plamo-tr-local#vulkan
$ cargo install --git https://github.com/conao3/rust-plamo-tr-local --features vulkan
```

The Vulkan build puts every layer of the model on the GPU unless you set `--gpu-layers`.

Your first translation downloads the `2b` model (1.81 GB) from Hugging Face into your cache directory. Run `plamo-tr-local model download-model` to download it ahead of time.

## Usage

Translate Japanese into English. `plamo-tr-local` prints JSON unless you ask for another format:

```console
$ plamo-tr-local text translate-text --text 今日はいい天気ですね。
{
  "TranslatedText": "The weather is nice today, isn't it?",
  "SourceLanguageCode": null,
  "TargetLanguageCode": "en"
}
```

Omit `--text` to read the text from standard input, and print the translation alone with `jq`:

```console
$ echo "Since it's raining today, I think I'll relax at home and read a book." \
    | plamo-tr-local text translate-text | jq -r .TranslatedText
今日は雨だから、家でゆっくり本を読んでいようと思う。
```

Fix the translation of a term with `--glossary`, and set the writing style of Japanese with `--writing-style`:

```console
$ plamo-tr-local text translate-text --text "Filter tasks by owner." \
    --glossary Source=owner,Target=担当者 --writing-style polite | jq -r .TranslatedText
担当者でタスクを絞り込みます。
```

Trade speed for accuracy with `--model-size`. Smaller models run faster, and larger ones translate better:

```console
$ plamo-tr-local text translate-text --model-size 0.8b --text 今日はいい天気ですね。
```

Translate many texts with the model loaded once. `batch-translate-text` reads one JSON object per line and writes each translation as soon as it is done:

```console
$ printf '%s\n' '{"Id": 1, "Text": "Configure your index"}' '{"Id": 2, "Text": "Delete an index"}' \
    | plamo-tr-local text batch-translate-text --target-language-code ja
{"Id":1,"TranslatedText":"インデックスを設定する"}
{"Id":2,"TranslatedText":"インデックスを削除する"}
```

## Commands

The command line follows the grammar of the AWS CLI: `plamo-tr-local [global options] <command> <subcommand> [--parameter value ...]`. You name each parameter, and `plamo-tr-local` takes no positional arguments.

| Command | Subcommand | Output |
|---|---|---|
| `text` | `translate-text` | `TranslatedText`, `SourceLanguageCode` (`null` when the model detects it), `TargetLanguageCode` |
| `text` | `batch-translate-text` | One JSON object per input line: `Id` and `TranslatedText`, or `Id` and `Error` |
| `language` | `list-languages` | `Languages`, a list of `LanguageCode` and `LanguageName` |
| `model` | `list-models` | `Models`, a list of `ModelSize`, `Url`, `Path`, and `Downloaded` |
| `model` | `download-model` | `ModelSize` and `Path` of the downloaded model |

### `text translate-text`

| Parameter | Meaning |
|---|---|
| `--text <TEXT>` | Text to translate. `plamo-tr-local` reads standard input if you omit it. |
| `--source-language-code <LANG>` | Source language. If you omit it, the model or `plamo-tr-local` detects it (see below). |
| `--target-language-code <LANG>` | Target language. If you omit it, `plamo-tr-local` translates Japanese text into English and anything else into Japanese. |
| `--writing-style <plain\|polite>` | Writing style of a Japanese translation. Needs the target `ja`. |
| `--context <TEXT>` | Text that helps the model read the input, such as the surrounding paragraphs or the kind of page. |
| `--glossary <Source=<term>,Target=<translation> ...>` | Translations of terms, separated by spaces. |
| `--model-size <0.8b\|2b\|8b\|31b>` | Size of the model. Defaults to `2b`. |
| `--model-file <PATH>` | A GGUF file of PLaMo 3 Translate to use instead of a cached model. Defaults to `PLAMO_TR_LOCAL_MODEL_FILE`. |
| `--dry-run` | Check the input and print the resolved language codes without loading or downloading a model. |
| `--offline` | Use only an explicit local model file or the requested model already in the cache. Fail if the model is missing instead of downloading it. |
| `--gpu-layers <N>` | Number of model layers to run on the GPU in a build with a GPU backend. Defaults to `PLAMO_TR_LOCAL_GPU_LAYERS`, or all layers. |

Either the source or the target must be `ja` or `en`. If you omit the source and the target is `ja` or `en`, the model detects the source language itself. For other targets, `plamo-tr-local` detects the source language with [whatlang](https://github.com/greyblake/whatlang-rs) and passes it to the model.

The model reads up to 32,768 tokens of input and output together. For a long text, `plamo-tr-local` splits at paragraph boundaries, then at line breaks if necessary. It keeps whitespace at the edges and between chunks, including CRLF; formatting within a chunk depends on the model. If a line is too long or generation reaches its output limit, the command reports an error rather than returning a partial translation.

To check a request without a model, run:

```console
$ plamo-tr-local text translate-text --text "A sample sentence." --source-language-code en --dry-run
{
  "SourceLanguageCode": "en",
  "TargetLanguageCode": "ja"
}
```

Dry runs check the language direction, writing style, and text, context, and glossary fields. They do not check model files, token limits, or translation quality.

### `text batch-translate-text`

`batch-translate-text` loads the model once and translates many texts. Each line of standard input is a JSON object:

| Key | Meaning |
|---|---|
| `Text` | Text to translate. Required. |
| `Id` | Any JSON value, copied into the output line. |
| `Context` | Text that helps the model read this input. |
| `Glossary` | A list of `{"Source": <term>, "Target": <translation>}`, added to `--glossary` for this input. |

It takes `--source-language-code`, `--target-language-code`, `--writing-style`, `--glossary`, `--model-size`, `--model-file`, `--gpu-layers`, `--offline`, and `--dry-run` like `translate-text`. When the target is inferred, the writing style applies only to rows translated into Japanese.

Output is always JSON Lines, regardless of `--output`. Blank lines are skipped. A row the model cannot take gets an `Error` instead of `TranslatedText`, and processing continues. Invalid JSON or a record that does not match the input schema stops the command with exit code 252 and the input line number. The model is loaded only after a row passes the checks that do not need a model. In a dry run, each valid record gets its `Id`, `SourceLanguageCode` and `TargetLanguageCode` instead of `TranslatedText`.

### `model list-models` and `model download-model`

`model download-model --model-size <SIZE>` downloads a model into the cache before your first translation. `model list-models` shows where each model lives and marks it downloaded if the cache entry is a readable file with a GGUF header. This does not verify that the full model is intact or compatible. If a cached file is invalid, move it out of the cache before retrying the download.

A download, including the one a first translation starts, fails with exit code 255 when the server sends nothing for 60 seconds. The limit applies to each wait, so a slow but steady download is not cut off. An error leaves no model in the cache; run the command again to restart the download from the beginning.

### Input from files

A value of `--text` or `--context` that starts with `file://` names a file to read, for example `--text file://article.txt`.

### Global options

| Option | Meaning |
|---|---|
| `--output <json\|text\|table>` | Output format. Defaults to `json`. `text` prints the values of an object tab-separated on one line and each list item on its own line. `table` escapes control characters to keep each row on one line. |
| `--debug` | Print the parameters, the llama.cpp log, the model load time, the token counts and timings (to the first token and of the whole output), and the full error chain to stderr. |
| `--version` | Print the version. |

`help` prints the help of each level: `plamo-tr-local help`, `plamo-tr-local text help`, `plamo-tr-local text translate-text help`.

### Environment variables

| Variable | Meaning |
|---|---|
| `PLAMO_TR_LOCAL_MODEL_FILE` | GGUF file to use when `--model-file` is not given. |
| `PLAMO_TR_LOCAL_CACHE_DIR` | Directory for downloaded models. Defaults to `plamo-tr-local` in the user cache directory (`~/.cache/plamo-tr-local` on Linux). |
| `PLAMO_TR_LOCAL_THREADS` | Number of CPU threads. Defaults to three quarters of the logical CPUs. |
| `PLAMO_TR_LOCAL_GPU_LAYERS` | Number of model layers on the GPU when `--gpu-layers` is not given. Defaults to all layers. |

### Exit codes

| Exit code | Meaning |
|---|---|
| 0 | Success. |
| 252 | The command line or a parameter is invalid (unknown command or parameter, unsupported language code, missing `--text` while standard input is a terminal, empty text, or `--writing-style` without the target `ja`). |
| 254 | The model cannot take the input: the language pair is not supported, the input contains the model's reserved tokens (`<\|plamo:`), a line is too long, or a translation did not finish within its output limit. |
| 255 | Any other failure, such as a failed download, an invalid model file, or a missing cached model in offline mode. |

## Models

`plamo-tr-local` uses the Q4_K_M GGUF files of [pfnet/plamo-3-translate-*-GGUF](https://huggingface.co/pfnet/plamo-3-translate-2b-GGUF):

| `--model-size` | File size |
|---|---|
| `0.8b` | 573 MB |
| `2b` | 1.81 GB |
| `8b` | 5.28 GB |
| `31b` | about 19.5 GB |

Speed on an Intel Core Ultra 5 225U (CPU only, 10 threads), translating the MIT License (169 words) into Japanese:

| `--model-size` | Total | Model load | First token | Output |
|---|---|---|---|---|
| `0.8b` | about 7 s | 2.8 s | 0.7 s after the load | 71 tokens/s |
| `2b` | about 16 s | 3.4 s | 2.9 s after the load | 23 tokens/s |

Speed on an AMD Radeon RX 570 (8 GB, Vulkan through RADV) with an Intel Core i5-8400, translating the same text:

| `--model-size` | Total | Model load | First token | Output |
|---|---|---|---|---|
| `0.8b` | about 3.7 s | 2.1 s | 0.1 s after the load | 153 tokens/s |
| `2b` | about 6.5 s | 2.7 s | 0.4 s after the load | 60 tokens/s |
| `8b` | about 12 s | 2.9 s | 1.4 s after the load | 23 tokens/s |

The same Core i5-8400 without the GPU (6 threads) takes about 6 s with `0.8b` (55 tokens/s) and about 17 s with `2b` (16 tokens/s).

The x86_64 Linux build targets `x86-64-v3` (AVX2, from Intel Haswell and AMD Excavator on), so llama.cpp uses the vector instructions.

## License

You can use `plamo-tr-local` under the [Apache License 2.0](LICENSE).

Preferred Networks licenses the PLaMo 3 Translate models that `plamo-tr-local` downloads under the [PLaMo Community License](https://plamo.preferredai.jp/info/plamo-community-license-en). Private and non-commercial use is free. Organizations with annual revenue of 1 billion yen or less can use the model for commercial purposes for free after they register on the [PLaMo commercial use form](https://forms.gle/mTL8tBLrMYXKNZD56). If you publish translations from the model, state that they are outputs of PLaMo. Read the license before you use the model.

## Development

```console
$ nix develop
$ make check
```

`make check` runs `nix fmt -- --ci`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`. The tests do not load a model.
