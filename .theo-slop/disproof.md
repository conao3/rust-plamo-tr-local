# Stage 2 independent review

Pinned audit `7d7b9e8cf0f1f17408f4ef0253b82189c7e68bbc`

7 survived / 3 disproved / 0 vetoed

Reviewed the six Stage 1 artifacts, library exports, CLI dispatch, callers, tests and CI. Preserve every symbol in api-surface.before.txt, both CPU and Vulkan builds, CLI schemas, options, validation and exit codes. No victim child sleep was found. Only standalone checks ran here. The 45-test baseline belongs to Stage 1.

## 1. Table display width (survived)

`src/output.rs:69-71,99-126`

I ran the extracted grid with A, U+65E5 and e plus U+0301. All rows have six scalars including borders, but their terminal widths are 6, 7 and 5. Control escaping leaves these characters intact. A translated string reaches this grid through run and render. Use display columns consistently for escaped cells and titles. Preserve JSON, text and ASCII output.

## 2. Long-title assertion (survived)

`src/output.rs:229-235`

The predicate rejects unequal byte lengths, but dropping just an overlong title would leave a uniform five-line grid and pass. Empty output also skips the closure. The exact Languages snapshot covers a title that already fits, so it misses this regression. Check the seven expected lines including the full heading, header and row in the long-title case.

## 3. Shared file fixture (survived)

`src/main.rs:759-768`

Two test processes can both write the same path, both read successfully and then race to remove it. The second removal fails even with identical contents. Sequential baseline runs cannot exclude this. Use an exclusively created private directory as in tests/cli.rs Fixtures. Keep the literal and file URL assertions.

## 4. Redundant language checks (survived)

`src/lang.rs:197-217`

The two named tests aid diagnosis, but both calls use explicit codes and empty text, bypassing detection. The typed test repeats both calls with unwrap_err and requires InputError, strictly covering is_err. No repository test selector refers to either name. Retain both pairs with case labels and the undetected 123 case. Keep CLI exit-code checks.

## 5. Local direction helpers (disproved)

`src/engine.rs:331-333, src/lang.rs:148-150`

Each private test module constructs a two-field Direction in one expression. Sharing the helper adds cross-module visibility for no extra checks. The engine fixtures and language expectations have separate uses. Future fixture growth is speculative.

## 6. Glossary conversion (disproved)

`src/main.rs:475-483,567-575`

Both commands move the same fields, but single translation borrows one vector while batch keeps shared defaults, clones them per row and appends local terms. The repeated conversion has no observed divergence, dead work or measured cost that a helper removes. Keep ordering and ownership unchanged.

## 7. LanguageCode serialization (disproved)

`src/main.rs:292-302`

The private wrapper carries a validated code into clap and debug JSON. Derive would normally keep the JSON string but dispatch through serialize_newtype_struct instead of serialize_str. No broken consumer or unused implementation was found. A stylistic substitution alone is insufficient.

## 8. Successful slow transfer (survived)

`src/model.rs:301-314`

The server must deliver the complete 28-byte body. It is never killed or cancelled. Ten 3-byte chunks including the short tail each wait 200 ms. Using 5-byte chunks gives six waits totaling 1.2 s instead of 2 s, still beyond the 1 s stall timeout with the same 800 ms per-gap margin. Keep the final file and byte assertions. This saves 800 ms of scheduled sleep, not a measured suite speedup. Leave the two stall reads, 300 ms deadlines and 20 s watchdog untouched.

## 9. Missing batch debug parameters (survived)

`src/main.rs:438-451,556-616`

CLI help and README.md:180 promise parameters on stderr. For a valid batch row with --debug --dry-run, batch_line_output returns before invoking the only closure that uses debug. The successful run path prints no diagnostics. Single translation logs before dry run. Emit one equivalent command summary on stderr without text, context, IDs or glossary contents. Preserve JSON Lines, status and lazy loading.

## 10. Repeated grouping work (survived)

`src/engine.rs:129-150`

Translator::translate supplies deterministic token counts to split. Appending whitespace preserves the trimmed prefix for both paragraph and fallback line grouping. Skip counting only after a successful combined check. Reset on a split and start unknown because a first unit may be oversized. Preserve separators and over-limit errors. The independent stress measurement below clears 1.5x only for the measured workload.

### Grouping benchmark

Compiled the pinned paragraphs, group and the guarded variant from 10wh.md with rustc 1.101.0, edition 2024, -O -C target-cpu=x86-64-v3. Compared both paragraph and inclusive line iterators at limits 0 through 7 on all six-line sequences from a, empty, space with CRLF, abcdef and U+3000 (otherwise LF terminated). All 250,000 comparisons matched. Timed a and b separated by 20,001 newlines with str::len and limit 4096. Both results preserved all separators and split before b. After one warmup pair, alternated BA and AB for 12 pairs. Median paired A/B was 544.32x, minimum 405.31x. This excludes tokenization and inference and makes no prediction for ordinary prose.

Raw paired nanoseconds are in `disproof.json`.

## CI lead outside the ten findings

Reject the separate CI cache proposal for now. One local restore omits runner transfer costs for a 512 MB archive and both Nix builds use separate sources. No runner savings were verified for caching, cancellation or timeouts. The workflow uses the two locked actions. No workflow or lock update is needed.

WORKFLOW_ACTIONS_LOCK_NEEDED: no
