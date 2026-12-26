# Devlish Standard Library (Current)

Last updated: 2026-10-25
Status: Current implementation inventory.

The Rust parser/compiler in `crates/devlish_core/src/lib.rs` and shared VM in
`crates/devlish_vm/src/lib.rs` define current behavior. Ruby parser and DSL
files are historical compatibility code, not the source of truth for current
native or WASM execution.

## Language layers

Control flow (`If`, `Otherwise`, `For each`, `While`, `Until`, `Try`, `Stop loop`,
`Start next iteration`), assignment (`Set`), definitions (`is`), and manifests
are surface grammar. Domain nouns and service names are not library functions.

Pure expression helpers compile into deterministic VM operations. File, HTTP,
model, clock, random, and tool operations dispatch through a host and can be
permission checked, governed by policy, and journaled. Host support differs:
the browser sandbox cannot execute native tools or access arbitrary files.

## Current operations

| Family | Implemented surface forms |
| --- | --- |
| Input and output | `Get name from the caller`, `Get multiline name from the caller`, `Read input`, `Read multiline input`, `Show`, `Respond with`, `Fail with` |
| Files | JSON/CSV/PDF/DOCX reads, XLSX cells, `Write`, `Overwrite`, `Export`, CSV export, `Append ... to file` |
| Filesystem | Copy, move, create directory, delete, exists, metadata, listing, globbing |
| Procedures | `Create an empty list named`, `Add x to y and save as total`, `Increase`, `Subtract`, `Multiply`, `Divide`, `Round`, `Find all matches for`, `Find the first match for`, `If any` |
| Collections | `Append value to items`, `Append value to items only if it is absent`, count, first, last, unique, flatten, reverse, sort, map, filter, reject, find, reduce, any/all, group, index, partition, take, drop, zip, chunk, union, intersection, difference |
| Aggregation | sum, average, minimum, maximum |
| Records | `Create a record named`, `Respond with:`, nested `record with` expressions, nested field reads and `Set` writes, keys, values, entries, field/shape checks, `type of` |
| Text | uppercase, lowercase, trim, normalize whitespace, slugify, title/sentence case, words, contains/starts/ends, length, replace, split, join, item, slice |
| Bytes | `bytes from text`, `bytes from hex`, `text from bytes`, `hex of`, `byte length of`, `join bytes left with right` |
| Text format | `format "<template>" with ...`: named record fields or positional `{0}` / `{}`, alignment, width, grouping, precision |
| Bounded lists | `integers from A to B`, `integers from A taking N`, `repeat X times N`, `cycle LIST taking N` (eager, at most 10,000) |
| Errors | `error "kind" saying "message"`; recovered `last_error` keeps that value. Plain `Fail with "text"` stays `{"message": "text"}` |
| Schedules | `schedule of LIST`, `steps of`, `next step after X in PLAN`. Ordered steps only; no parallel spawn |
| Patterns | matches the pattern, first/all matches, replace matches, split by pattern, ignoring case |
| Numbers | numeric arithmetic in words, modulo, integer division, powers, squared/cubed, bitwise and/or/xor/not, shifts, decimals, fractions, conversion, exact rounding |
| Dates | `the date N days after start`, days between, business days between |
| Effects | HTTP Get/Post/Put/Patch/Delete, `Send prompt to the model`, `Send batch to JEV`, current time, random number, `Run catalog tool` |
| Checks | must validations, `Require`, `Record whether` |
| Composition | `Import`, `Use`, qualified module references, class methods, helper callbacks, `Pause for` |

Collection callback expressions compile to inline loops; methods are inlined
at compile time, and recursion is rejected. Callback bindings share the flat
variable namespace. See `LANGUAGE_REFERENCE.md` for exact syntax and semantics.

## Bundled modules

`Use the math module.` and selective imports such as
`Use pi and tau from the math module.` expose bundled `.dvl` module sources.
Qualified reads use possessives such as `math's pi`. The bundled sources
currently include math constants, a math_helpers placeholder, and a json module
version placeholder; there is no bundled statistics module.
The bundled sources live in `stdlib/`; module names and the stdlib version are
included in compiled artifact metadata and sources join the source-hash closure.

## Execution and policy

The application supports an interactive prompt, direct source execution, and
an HTTP server. These are host entry points, not additional parser modes.
Local tool execution uses declared tool capabilities and operator-captured
working-directory/PATH roots. Policy decisions support allow, deny, and abstain;
operator-selected defaults resolve only explicit abstentions. Signed production
admission, containment, durable launch reservations, terminal capture evidence,
and output disclosure checks remain distinct from ordinary local execution.

See `APPLICATION.md`, `../examples/local_tools/README.md`, and
`LANGUAGE_REFERENCE.md` for configuration, runnable examples, and profile limits.
