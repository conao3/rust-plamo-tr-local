# Stage 1 source and test audit

All six source files and tests/cli.rs cover 23 library tests, 15 binary tests
and seven CLI integration tests. The ten findings below await independent
review. No source or test changes are included.

## 1. bug (src/output.rs:69-71,99-126)

Table padding counts Unicode scalars. A Japanese character such as 日 occupies two terminal columns but contributes one to width. A combining mark has the opposite effect. Compare right borders for 日 and A in the same column using display widths.

## 2. test gap (src/output.rs:229-235)

The long-title test accepts empty output because all on an empty iterator never evaluates widths[0]. A grid with the title omitted can also pass. Require the title and expected rows before comparing widths.

## 3. test race (src/main.rs:759-768)

reads_values_from_files writes and removes a fixed name in the system temp directory. Concurrent test binaries can remove each other's input. Use a private fixture directory per run.

## 4. duplicate tests (src/lang.rs:197-217)

The ko to fr and en to en is_err assertions repeat the exact inputs of resolve_errors_are_input_errors. Its unwrap_err also requires failure and the downcast checks the error type. Preserve both pairs and the undetected case.

## 5. duplicate helper (src/engine.rs:331-333, src/lang.rs:148-150)

Both direction test helpers only construct Direction from the same two fields. A shared test constructor would remove duplication if the fixtures grow.

## 6. duplicate logic (src/main.rs:475-483,567-575)

Single and batch commands consume the same optional glossary and map each GlossaryTerm into Term field by field. One conversion helper can preserve ownership and ordering.

## 7. redundant wrapper (src/main.rs:292-302)

LanguageCode wraps a static string and implements Serialize by forwarding to serialize_str. Deriving Serialize for the newtype preserves its JSON string representation. Keep parse_language validation.

## 8. slow sleep (src/model.rs:301-314)

The successful slow-response test sends 28 bytes in ten chunks with a 200 ms sleep before each, totaling 2.0 s. This server thread demonstrates progress beyond the 1 s timeout. Preserve the timing property and scheduling margin. No child is killed or cancelled.

## 9. diagnostic gap (src/main.rs:438-451,556-616)

The debug flag promises parameters. Single translation prints them, but batch translation passes debug only to model loading. A valid batch dry run emits no parameter diagnostics. A shared summary should omit user text and glossary content.

## 10. repeated work (src/engine.rs:129-150)

Grouping trims and counts a growing prefix even when a blank unit leaves its trimmed contents unchanged. See 10wh.md for the measured case and the condition required to reuse a previous result.

## Checks without findings

No test is guaranteed to pass. Finding 2 can still detect unequal row lengths.
No dead legacy path or comment merely restating code was identified. Clap
documentation supplies user-facing help. The timeout fixtures wait for a
connection to close. No victim-process sleep is flagged. CLI preflight and
library validation protect separate entry points and preserve exit codes.
