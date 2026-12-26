# Devlish Language Reference (Authoring Guide)

Status: Current authoring guide.

## Procedures and skills

A skill declares its purpose, inputs and results in the same file as the procedure. Indent each section. Omit Inputs when there are none. Name the permissions the procedure needs.

```devlish
Skill: Route a ticket
Purpose:
  Choose a queue from the ticket title.
Inputs:
  Ticket
Results:
  Queue
Procedure:
  Get ticket from the caller with prompt "Which ticket?"
  Set queue to "general".
  If title of ticket contains "password", ignoring case:
    Set queue to "security".
  Respond with:
    queue: queue.
```

Run `devlish describe FILE` to read the manual from source or compiled bytecode. It shows the declared purpose, inputs, results and permissions without running the procedure. Input labels describe the interface. The caller and file instructions still obtain the data. The host still checks admission, permissions, policy and budgets.

Put the condition first. Indent its actions. A period can end an instruction or field value. Keep punctuation inside quotes when it belongs to the value. Leave import paths unchanged. Use the articles shown in each phrase.

### Lists and records

```devlish
Create an empty list named decisions.
Create a record named decision:
  ticket id: ticket id of ticket
  queue: queue
Append decision to decisions.
Append decision to decisions only if it is absent.
Find all matches for entry in decisions where queue of entry equals "security" and save as referrals.
If any entry in referrals where ticket id of entry equals 10:
  Show "Ticket 10 needs review."
```

`Append` puts one item at the end of a list and keeps duplicates. The conditional form skips a value already present and preserves earlier duplicates. Use `Find the first match for` to get one match. Choose a member name distinct from other names in the procedure. Use a quoted field label to keep an external key exactly as written.

Use indented fields after `Create a record named …:` and `Respond with:`. Each field needs a unique name and a value. A nested expression can still use a record literal.

### Quantities

```devlish
Subtract stock quantity from target quantity and save as shortage.
If shortage is greater than 0:
  Multiply shortage by unit cost and save as cost.
  Increase order cost by cost.
  Add shortage to stock quantity and save as new quantity.
Divide available units by units per box and save as boxes.
Round boxes down to a whole number and save as full boxes.
```

`Add` requires two numbers and a result name. It rejects text and lists. Use `Append value to items` for a list and `Append text to file path` for a file. Arithmetic with `and save as` writes a named result. `Increase` updates a running total. Rounding down uses numeric conversion and floor division by one. Keep monetary values in decimal arithmetic when precision matters.

### Decisions and tools

```devlish
If tool id of request equals "grep":
  Deny the request because "This workflow only lists files."
Defer to the operator's default decision because "The operator controls directory access."
```

Each decision returns the decision and its reason together. `Allow the request because "…"` returns `allow`. Denial returns `deny`. Deferral returns `abstain` and leaves the decision to the operator's configured default. No decision grants a permission that the host has withheld.

`Run catalog tool "ls" with argument "-1" and save as result` builds a one-argument request. For a prepared request use `Run catalog tool request as result`. Both go through the catalog and host checks.



Devlish is documented as a controlled subset of English.
Internal grammar notation is descriptive only.

For a statement grammar outline and links to the current implementation, see
`docs/LANGUAGE_GRAMMAR.ebnf`.

For the current reserved-word lists and definitions, see
`docs/RESERVED_WORDS_CURRENT.md`.

For the current split between surface grammar, built-in nouns, and the actual
core standard library, see `docs/STANDARD_LIBRARY_CURRENT.md`.

For the compiler and VM path, see `docs/NATIVE_COMPILATION_PLAN.md`.

For the beginner-first teaching plan, see `docs/BEGINNER_COURSE.md`.

For the current language gaps that affect teaching and beginner coverage, see
`docs/DEVLISH_LANGUAGE_GAPS.md`.

This is the practical grammar for writing `.dvl` files today. The current
implementation is the Rust compiler and shared bytecode VM; `.dvl` files run
directly through `devlish --run` or compile explicitly to `.dvlc.json`.

The current application also offers `devlish` for an interactive prompt and
`devlish --server` for the HTTP service. See `docs/APPLICATION.md` for
configuration, project overrides, and the differences between host profiles.

## 1) File Basics

- One statement per line.
- `#` starts a comment.
- Blank lines are allowed.
- Author files in:
  - `app/devlish/rules/*.dvl`
  - `app/devlish/definitions/*.dvl`
  - service or tool adapters declared by the host runtime

## 2) Rule File Grammar (Most Common)

### Read a file

```text
Read text from "notice.txt" as notice
Read JSON from "invoice.json" as invoice
```

### Get console input

```text
Get user name from the caller with prompt "What is your name?"
Get multiline review notes from the caller with prompt "Paste the review notes"
Read input as favorite color
Read multiline input as raw notes
```

`Get name from the caller` saves one input value. Use `with prompt` to supply the question. `Get multiline name from the caller` marks the value
as multi-line input. `Read input` saves input without a prompt.
`Read multiline input` reads several lines.

### Produce output

```text
Show user_name
Show "done"
Overwrite user_name to file "tmp/name.txt"
Export report to "tmp/report.json"
Export rows to "tmp/rows.csv" as CSV
Append "processed\n" to file "tmp/run.log"
```

`Show` emits a value and lets the program continue.

Use `Overwrite value to file path` to replace file contents. Use `Append value to file path` to keep the current contents and add text at the end. Use `Export` for serialized output, including JSON records and CSV tables. The host checks the path and mode for each operation. The permission remains `Write files`.

### Read typed files

```text
Read JSON from "packet.json" as packet
Read CSV from "invoices.csv" as invoices
Read cell "B2" from worksheet "Sheet1" as total_amount
Read PDF text "packet.pdf" as packet_text
Read DOCX text "contract.docx" as contract_text
```

JSON and CSV reads use the host file reader at runtime and save structured
records/lists. PDF, DOCX, and XLSX reads use host-provided typed file effects.

CSV reads use the first nonblank record as headers and return a list of records
with string field values. Headers are trimmed, lowercased, and sanitized to
underscore-separated keys. LF and CRLF separate records outside double-quoted
fields; inside quoted fields, commas and line breaks (including blank lines)
are preserved exactly, and doubled quotes (`""`) decode to a single quote.
The final record needs no trailing newline. Blank records are skipped; missing
columns become `null`, and extra columns are ignored. An unclosed quoted field
fails the read.

### Define terms

```text
liability cap is the maximum amount payable
Termination Clause is required language for ending the agreement
```

Use `is` for definitions.

### Require content

```text
Require notice contains "payment terms"
Require invoice has fields amount, status
Set total to amount of invoice
```

Use `contains` to search text. Use `is in` for list membership. Read a field from a named record with `of`. A required field can still have a null value. Check the value separately.

### Validate values

```text
liability_cap must be at least 1000000
termination_days must be at most 30
status must equal "approved"
notes must contain "signed"
invoice_code must match the wildcard "INV-*"
contact_email must be present
legacy_field must be missing
status must be one of list of "approved", "pending"
contract_value must be at least 10000
```

Empty text:

```text
If note is empty:
  Fail with "A support note is required."
If notes is blank:
  Fail with "Notes are required."
If note is not empty:
  Show note
```

Use `is missing` for null and `is present` for a value other than null. Empty text, lists, records and bytes have size zero. Blank text contains only whitespace or has zero length. Null is neither empty nor blank. To require meaningful text, check presence and type before testing for blank text.

Validation statements record structured validation results and fail the run when
the rule does not pass. Use `Require` for arbitrary conditions, `Record whether` for
test assertions, and `must` validation phrases for business-rule
checks on named values.

### Assign a value

Use `Set` for a name or a field. Put the condition on an If line before the action. Use `equals` inside a comparison. If a name includes the word `to`, use underscores in that name so the parser can find the delimiter.

`Set` changes a value. `Set new name to old name` copies the current value to another name.

```text
Set tasks to list of "draft", "check"
Append "send" to tasks
Remove last item from tasks and save as next_task
Set action to next_task
```

Here `action` is "send" and `tasks` contains "draft" and "check".

```text
Set total exposure to liability_cap plus deductible
If risk score is greater than 70:
  Set adjusted amount to base amount plus surcharge
```

Use `plus`, `minus`, `times` and `divided by` for numbers. Compare with `equals`, `is not`, `is at least`, `is at most`, `is greater than` or `is less than`. Combine conditions with `and` or `or`.

### Lists, records, and helpers

```text
Set statuses to list of "approved", "pending", and "rejected"
Create a record named invoice:
  amount: 1200
  status: "pending"
Set first_status to first of statuses
Set invoice_amount to amount of invoice
Set amount of invoice to 1300
Set sorted_statuses to sort statuses
Set invoice_keys to keys of invoice
Set cleaned_statuses to map statuses to trim of item
Set kept_statuses to reject cleaned_statuses where item equals "pending"
Set status_count to reduce kept_statuses starting at 0 with total and item to total plus 1
Find the first match for item in invoices where status of item equals "pending" and save as pending_invoice
Find all matches for item in invoices where amount of item is at least 1000 and save as large_invoices
Set by_status to group invoices by status
Set indexed_invoices to index invoices by invoice_id
Set first_three to take 3 of invoices
Set remaining to drop 3 of invoices
Set chunks to chunk invoices by 10
Set combined_statuses to union of statuses and archived_statuses
```

### Callback expressions in collection helpers

`map`, `filter`, `reject`, `find`, `any of`, `all of`, `reduce`, and
`sort ... by` accept an arbitrary expression over each element, not just a
field name. The current element is bound to `item` (reduce lets you name both
the accumulator and the element). Reach an element's record fields with
`<field> of item`:

```text
Set doubled to map xs to item times 2
Find all matches for item in invoices where amount of item times quantity of item is greater than 1000 and save as large_totals
Find all matches for item in invoices where status of item equals "open" or status of item equals "new" and save as open_or_new
Find the first match for item in invoices where amount of item is greater than cap and save as first_big
Set any_overdue to any of invoices where days of item is greater than 30
Set all_flags_set to all of flags
Set total to reduce xs starting at 0 with total and item to total plus item
Set by_value to sort invoices by amount of item times quantity of item
```

These compile to inline loops over the list; there are no function values at
runtime, so behavior is fully deterministic and journals identically to the
equivalent `For each` loop. Like `For each`, the `item` binding lives in the
flat variable namespace: an outer variable with the same name is overwritten
by the loop.

In class-style programs a helper method can be the callback. `using <method>`
calls the method once per element with the element as its argument:

```text
Set cleaned to map raw_rows using normalize row
Set kept to filter rows using is valid
```

Method calls (including these helper callbacks) are inlined at compile time,
so recursive method calls are a compile error.

Nested field reads and writes use the same English path shape:
`amount of invoice of packet`. `Set amount of invoice of packet to 1300`
updates `packet.invoice.amount`; missing intermediate records are created during
the update, while reads of missing fields return `null`.

Record field requirements and schema-like shape checks are available in
conditions:

```text
Create a record named invoice_shape:
  amount: "number"
  customer: "text"
Require invoice has fields amount, customer
Require invoice matches shape invoice_shape
```

Use commas for multiple field names in `has fields`; `and` keeps its normal
boolean meaning in conditions. Shape values use simple type names such as
`text`, `number`, `boolean`, `list`, `record`, `bytes`, `error`, `schedule`,
and `any`.

Current helpers include `count`, `first`, `last`, `unique`, `flatten`,
`minimum` / `min`, `maximum` / `max`, `sum`, `average`, `reverse`, `sort`,
`find`, `filter`, `reject`, `any`, `all`, `group`, `index`, `partition`,
`take`, `drop`, `zip`, `chunk`, `union`, `intersection`, `difference`,
`uppercase`, `lowercase`, `trim`, `normalize whitespace`, `slugify`,
`title case`, `sentence case`, `words`, `text contains fragment`,
`text starts with prefix`, `text ends with suffix`, `byte length of`, `round`, `abs`,
`replace`, `split`, `join`, `item`, `slice`, `keys`, `values`, `entries`,
`has_fields`, `matches_shape`, `type of`, `bytes from text`, `bytes from hex`,
`text from bytes`, `hex of`, `format`, `integers from`, `repeat`, `cycle`,
`error ... saying`, and `schedule of`.

### Arithmetic operators

Beyond `plus`, `minus`, `times`, and `divided by`:

```text
Set remainder to total modulo 3
Set buckets to total integer divided by 12
Set growth to principal times decimal 1.05 to the power of years
Set area to side squared
Set volume to side cubed
```

- `modulo` follows Python's sign rules: `-7 modulo 3` is `2` for
  integers and fractions; decimals keep the dividend's sign.
- `integer divided by` floors for integers, floats, and fractions;
  decimals truncate toward zero (Python `Decimal` semantics).
- `to the power of` binds tighter than `times`, so
  `3 times 2 to the power of 2` is `12`. `squared` and `cubed` are shorthand
  for powers of 2 and 3. Decimal and fraction exponents must be whole
  numbers (fractional powers require an explicit float conversion).
- Modulo or integer division by zero is a loud error for every numeric kind.

Bitwise operations use whole numbers. Boolean `and` / `or` are unchanged.

```text
Set masked to 6 bitwise and 3
Set either to 6 bitwise or 3
Set mixed to 6 bitwise xor 3
Set flipped to bitwise not of 0
Set shifted to 1 shifted left by 3
Set back to 8 shifted right by 1
```

- `bitwise or` binds loosest, then `bitwise xor`, then `bitwise and`, then
  shifts, then `plus`. `1 plus 2 bitwise and 7` is `3`.
- `bitwise not of` is two's-complement inversion, so `bitwise not of 0` is `-1`.
- A shift count must be from 0 through 62. A negative shift, a non-integer,
  or a shift that overflows is an error.

### Exact numbers: decimals and fractions

Plain numbers are floats (with whole numbers kept as integers). For money and
other exact arithmetic, use decimals and fractions:

```text
Set price to decimal 19.99
Set total to price times 3
Set tax to round total times decimal 0.0825 to 2 decimal places
Set share to fraction 1 over 3
Set sum_exact to sum of list of decimal 0.1, decimal 0.2, decimal 0.3
Set converted to decimal of some_number
Set plain to numeric value of total
```

- `decimal <digits>` is exact from the source text: `decimal 19.99` is
  exactly 19.99, and `decimal 19.99 times 3` is exactly 59.97. `decimal of X`
  converts a number or string at runtime; a bad literal is a compile error.
- `fraction A over B` is an exact rational, always reduced (`fraction 2 over
  6` is 1/3). Read parts back with `numerator of f` / `denominator of f`.
  A zero denominator is a compile error when literal, a loud runtime error
  otherwise.
- Integers combine exactly with decimals and fractions. Mixing a decimal or
  fraction with a float in arithmetic is a loud error; convert explicitly
  with `decimal of X` or `numeric value of X` so precision loss is a
  decision, not an accident. Comparisons across kinds are allowed and compare
  quantities (`decimal 5.0 equals 5` is true).
- `round X to N decimal places` rounds exactly, defaulting to banker's
  rounding (half even). Add `rounding half up` (or `half down`, `up`, `down`,
  `ceiling`, `floor`) for other modes. The result is a decimal.
- `sum of`, `average of`, `minimum of`, `maximum of`, and `sort` are exact
  over lists containing decimals or fractions.
- Use `format "total: {}" with decimal 19.99` for text. JSON preserves the decimal tag and its exact value.

### Bytes

Binary values are exact bytes, not text. Text is encoded and decoded as UTF-8:

```text
Set payload to bytes from text "hi"
Set raw to bytes from hex "6869"
Set plain to text from bytes payload
Set digits to hex of payload
Set size to byte length of payload
Set kind to type of payload
Set joined to join bytes left with right
```

- `bytes from text <text>` encodes UTF-8.
  A quoted form folds at compile time.
- `bytes from hex "<hex>"` reads an even number of hex digits. A bad quoted
  literal is a compile error; a bad runtime value fails the program.
- `text from bytes <bytes>` decodes UTF-8 and fails when the bytes are not
  text. `hex of <bytes>` returns lowercase hex.
- `byte length of` a bytes value is the byte count. `type of` returns `"bytes"`.
  Use `join bytes left with right` for two byte sequences.

- In JSON output, bytes are a tagged record
  (`{"__type": "bytes", "value": "6869"}`). A shape check for `bytes` matches
  that value; a shape check for `record` does not.

### Text formatting

`format` fills a template. A single record supplies named fields. Any other
`with` clause supplies positional values, split on `and`.

```text
Set label to format "{name} owes {amount:.2}" with record with "Ada" as name and decimal 19.9 as amount
Set padded to format "{0:*>6}" with 42
Set grouped to format "{0:,.2}" with 1234567.5
```

- `{{` and `}}` are literal braces. A missing field, a missing index, an
  unclosed brace, or a bad spec fails the program.
- After the colon, a spec may set an optional fill character and `<`, `>`, or
  `^` alignment, a width, a `,` thousands separator, and `.N` precision from
  0 through 28. Precision uses banker's rounding for decimals.
- A fraction with a precision fails and asks for a decimal conversion.

### Bounded lists

`count`, `repeat`, and `cycle` build ordinary lists. They are eager and stop
at 10,000 values.

```text
Set span to integers from 1 to 3
Set taken to integers from 0 taking 3
Set reps to repeat "x" times 2
Set cycled to cycle list of 1, 2 taking 5
```

- `integers from A to B` is inclusive. It is empty when B is less than A.
- A negative count, or a count above 10,000, is an error. Cycling an empty
  list for a positive count is an error.

### Typed errors

`error "<kind>" saying "<message>"` builds an error value. `Fail with` that
value stores it as `last_error` when a `Try` recovers. A plain text failure
still stores `{"message": "..."}`.

```text
Set problem to error "parse" saying "bad json"
Try:
  Fail with problem
Otherwise:
  Set recovered_kind to kind of last_error
```

### Schedules

A schedule is an ordered list of steps. Devlish runs those steps with the
existing sequential loop and journaled effects. It does not start parallel
work.

```text
Set plan to schedule of list of "read", "check", "write"
Set nxt to next step after "read" in plan
Set done to next step after "write" in plan
```

- `type of` a schedule is `"schedule"`. A shape check for `record` does not
  match. `steps of plan` reads the `steps` field, the same field access a
  record uses.
- The next step after a missing step, or after the last step, is null.

### Pattern (regex) helpers

Regular-expression helpers use standard regex syntax inside a double-quoted
pattern, with an English surface:

```text
If code matches the pattern "^[A-Z]{2}-[0-9]+$":
  Set ok to true
Set m to first match of "(?P<user>[a-z]+)@(?P<host>[a-z]+)" in email
Set nums to all matches of "[0-9]+" in text
Set clean to replace matches of "[0-9]+" in text with "#"
Set parts to split text by pattern "[,;] *"
Set hits to all matches of "abc" in text ignoring case
```

- `matches the pattern` (or `matches pattern`) is a condition: true when the
  pattern is found anywhere in the text (anchor with `^`/`$` for a full
  match).
- `first match of` returns a match record with `text`, `start`/`end`
  (character offsets), `groups` (positional captures, null when unmatched),
  and `named` (named captures via `(?P<name>...)`) — or `null` when nothing
  matches.
- `all matches of` returns the matched strings; `replace matches of ... with`
  replaces every occurrence (`$1` / `${name}` in the replacement refer to
  captures); `split ... by pattern` splits on every match.
- A trailing `ignoring case` makes the pattern case-insensitive. Inline flags
  such as `(?im)` also work inside the pattern.
- An invalid pattern written literally is a compile error; an invalid pattern
  arriving through a variable fails the run loudly.
- Plain `replace X in Y with Z` and `split X by Y` are unchanged: they match
  literal text, never patterns.

### Date helpers

```text
Set due_date to the date 7 days after "2026-06-30"
Set span to days between "2026-06-30" and due_date
Set business_span to business days between "2026-06-30" and due_date
```

Date helpers use ISO `YYYY-MM-DD` strings. Invalid dates produce `null` or an
empty string depending on the helper. Business days count Monday through
Friday and do not include a holiday calendar.

### Loops and loop control

```text
For each status in statuses:
  Show status

While retry_count is less than 3:
  Set retry_count to retry_count plus 1

Until status equals "complete":
  Set status to "complete"
```

Use `Start next iteration` inside a loop to skip the rest of the current pass. In `For each`,
it advances to the next item; in `While` and `Until`, it rechecks the condition.
Use `Stop loop` to stop the loop. Both affect the nearest enclosing loop.

### Choosing one value

```text
Case effect:
  When "read_file":
    Respond with "read"
  When "write_file":
    Respond with "write"
  Otherwise:
    Respond with "other"
```

`Case` compares its value with each `When` value, in order. The first match
runs, and later `When` arms do not run. `Otherwise` runs when nothing matches.
A `Case` without `Otherwise` continues after the `Case` when nothing matches.
A `When` after `Otherwise` is a compile error.

A line such as `When an Order is created:` outside `Case` is still a trigger.
It does not choose a branch.

### Failure, requirements, and recovery

```text
Require review_status equals "approved" otherwise fail with "Review must be approved"

Try:
  Require review_status equals "approved" otherwise fail with "Review must be approved"
Otherwise:
  Set review_status to "manual_review"

Fail with "Contact email is required"
```

`Try` runs the indented body. If a validation, requirement, service call, file
read/write, or explicit `Fail with` errors, Devlish stores `last_error` and
runs the `Otherwise` body instead of stopping the whole program.

`Stop loop` and `Start next iteration` close recovery scopes they exit. A later failure cannot
enter an exited block's `Otherwise`; a `Try` surrounding the loop remains active.
Loop control inside `Otherwise` follows the same rule; that block's own recovery
handler has already been removed. Closing scopes counts toward instruction limits.

### Assertions and test runs

```text
Set amount to 1200
Record whether amount equals 1200 as "amount-is-1200"
Export assertions to "tmp/assertions.json"
```

A failed assertion records the result and lets execution continue. Use `Require` to interrupt the workflow on failure. Run with `devlish run file.dvl --test` to make failed assertions produce a
non-zero exit status.

### Imports and checkpoints

```text
Pause for "Approval needed" saving context as approval_state
```

`Import "shared_rules.dvl"` resolves relative files at compile time. If a project has
`devlish.toml`, imports also search the project root, `devlish/`, and `lib/`.
Workflow fragments imported inside class-style methods are inlined before
bytecode compilation. Duplicate imports and imported-name collisions produce
compile diagnostics. `Pause for` pauses execution and returns structured
context to the caller.

### Modules and Use

```text
Use the math module.
Use pi and tau from the math module.

Set circumference to math's tau times radius
Set c to math's pi times diameter
```

`Use` brings in a named, namespaced module (DEVL-131). Unlike `Import`, which
inlines a file's symbols into the flat namespace, a `Use`d module keeps its
symbols behind the module name:

- `Use the math module.` makes the module's symbols available only through
  qualified possessive references: `math's pi`. Module symbols never collide
  with local names.
- `Use pi and tau from the math module.` additionally binds the chosen
  symbols to their plain names at the Use site; binding a name the file
  already defines is a compile error.
- Module names resolve to the standard library bundled inside the toolchain
  first (so `Use the math module` works identically in the CLI, MCP server,
  and browser WASM compiler, with no filesystem), then to `<name>.dvl` on the
  usual search paths (`devlish.toml` project dirs, `DEVLISH_PATH`,
  `~/.devlish/lib/`).
- Modules ending in `s` use the trailing-apostrophe possessive:
  `statistics' mean` (for a user-supplied statistics module, not a bundled one).
- Repeating `Use` for the same module is legal; the module body is inlined
  once per compilation unit.
- Bundled module sources join the artifact's `source_hash` closure (listed as
  `stdlib:<name>.dvl` in `source_files`), and the package records the stdlib
  version and module names under a `stdlib` key, so governed artifacts stay
  tamper-evident.

Qualified references to modules that were never `Use`d, or to names a module
does not define, are compile errors.

### Notifications

```text
Send email to "legal@company.com"
If contract_value is greater than 500000:
  Notify operations team
```

### HTTP Requests

Devlish provides HTTP verbs as native keywords for fetching and sending data
to web APIs. Each verb is its own English-natural construct.

**Retrieving data:**

```text
HTTP GET "https://api.census.gov/data/2020/acs" as census_data
```

**Submitting data:**

```text
Post to "https://api.example.com/submit" with payload as response
```

**Updating a resource:**

```text
Put to "https://api.example.com/items/42" with updated_item as response
```

**Removing a resource:**

```text
Delete the url at "https://api.example.com/items/42" as response
```

The response is a record with `status`, `headers`, and `body`. If the
response content type is JSON, `body` is a parsed record; otherwise it
is a string.

| Verb | Syntax | Has body |
|------|--------|----------|
| HTTP GET | `HTTP GET "<url>" as <var>` | No |
| Post | `Post to "<url>" with <body> as <var>` | Yes |
| Put | `Put to "<url>" with <body> as <var>` | Yes |
| Delete | `Delete the url at "<url>" as <var>` | No |

### Filesystem Operations

Devlish provides native keywords for common filesystem operations. Each
compiles to a dedicated opcode and dispatches through the host.

**Copying and moving files:**

```text
Copy file from "/inbox/receipt.pdf" to "/receipts/2026-07/receipt.pdf"
Move file from "/tmp/draft.txt" to "/archive/final.txt"
```

Both create parent directories automatically. Copy supports directories
(recursive).

**Creating and deleting:**

```text
Create directory "/receipts/2026-07/"
Delete file "/tmp/scratch.txt"
```

`Delete file` removes files or directories (recursive).

**Checking existence and metadata:**

```text
Check if "/inbox/receipt.pdf" exists as file_found
Read file information for "/inbox/receipt.pdf" as info
```

`Check if ... exists` stores `true` or `false`. `Read file information` returns a
record with `path`, `type` ("file", "directory", or "symlink"), `size`
(bytes), and `modified` (Unix timestamp).

**Listing and globbing:**

```text
List files in "/inbox/" as entries
Find files matching "*.pdf" in "/inbox/" as pdf_files
```

`List files` returns a sorted list of filenames (not full paths).
`Find files matching` uses glob patterns and returns a sorted list of full
paths. Both return lists that can be iterated with `For each`.

| Keyword | Syntax | Returns |
|---------|--------|---------|
| Copy file | `Copy file from <src> to <dst>` | (none) |
| Move file | `Move file from <src> to <dst>` | (none) |
| Create directory | `Create directory <path>` | (none) |
| Delete file | `Delete file <path>` | (none) |
| Check if exists | `Check if <path> exists as <var>` | boolean |
| Read file information | `Read file information for <path> as <var>` | record |
| List files | `List files in <path> as <var>` | list |
| Find files matching | `Find files matching <pattern> in <dir> as <var>` | list |

### Structured Output

A Devlish program can return structured data to its caller using `Respond`
and `Fail`.

**Returning a result (exit 0):**

```text
Respond with:
  status: "completed"
  files: file_list
```

`Respond` serializes the value as JSON, writes it to the program's output,
and stops execution. This is how a program returns data when called as a tool.

**Returning an exception (exit 1):**

```text
Fail with "Something went wrong"
```

When `Fail` receives a record, it serializes the value as JSON and exits with
a non-zero code. When it receives a string, it exits with the error message
as before.

The calling system (an LLM, another tool, or a human) interprets the JSON
based on context. The program author controls the shape of the response.

### Service Calls (Legacy)

The following patterns compile to the `SERVICE_CALL` opcode. They require a
host that provides the named service (e.g., a WASM host with service bindings).
For HTTP-based integrations, prefer the HTTP keywords above.

```text
Send email via NotificationService to mailbox
Send message via MessagingService to queue
```

### Outbound Language Models

Devlish programs can **call** an LLM through a journaled host effect. Prefer
this over ad-hoc HTTP when the intent is model completion.

```text
Permissions:
  Call language models

Send prompt to the model and save as draft
Send prompt to the model expecting JSON and save as classification
Send prompt to the model "claude-sonnet-4-20250514" and save as answer
```

Configure providers in `~/.devlish/config.toml` (see `devlish harness init-config`).
Credentials resolve through the existing `.env` / `--env` chain
(`ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, etc.).

CLI:
```bash
devlish harness run workflow.dvl --provider anthropic --model claude-sonnet-4-20250514 \
  --policy policy.dvl --policy-log model-policy.jsonl
devlish serve --bind 127.0.0.1:7420
```

### Local tools and policy

The tool request is a record containing a program or catalog ID and an argument list. Devlish passes arguments directly; it does not insert a shell.

```text
Run catalog tool tool_request as tool_result
```

Declare the capability separately in the manifest:

```text
Permissions:
  Run catalog tool "ls"
```

`Run catalog tools` declares the unscoped capability. A scoped permission allows only the named tool.

A complete local workflow can construct the request inline:

```text
Permissions:
  Run catalog tool "ls"

Run catalog tool "ls" with argument "-1" and save as tool_result
Respond with "Local tool completed."
```

In ordinary file mode, tool IDs resolve through the startup working directory and operator PATH. IDs are simple program names, never paths. The startup directories are captured outside model input. This local profile is a location guardrail: allowed programs run with the current user's access, rather than inside a filesystem or network sandbox. Signed catalog execution and verified admission are separate profiles.

## Policy decisions

A policy is another Devlish program. It receives the effect and request, then returns a decision and a nonempty reason:

```text
Deny the request because "This effect is forbidden."
```

Decisions are `allow`, `deny`, or `abstain`; legacy boolean `allow` decisions remain supported. Explicit denials always block. Invalid, conflicting, missing, or failed decisions block as well.

`--default-authorization allow-unless-forbidden` permits an explicit abstention; `deny-unless-allowed` blocks it. This flag requires both `--policy` and a fresh `--policy-log` path. It never removes program capability checks. In interactive mode, `DEVLISH_DEFAULT_AUTHORIZATION` selects the posture; the default is `allow-unless-forbidden`. File mode defaults to denying abstentions.

## Captured output and evidence

Local execution bounds each stream to 64 KiB and execution/capture to five seconds. Capture failure, abnormal termination, invalid UTF-8, or exceeded limits withhold output. A normal nonzero exit code is preserved for the program to interpret.

Authorization to execute a tool does not authorize disclosure of its output. Policies can govern subsequent model calls and responses independently; the local example returns a fixed acknowledgement instead of captured filenames.

Default policy logs record commitments and decisions. `--policy-evidence` opts into sensitive request/result capture for protected replay evidence. Terminal capture evidence and independent verification, signed launch reservations, and one-attempt broker continuation are separate audit mechanisms; ordinary local execution does not establish verified containment.

For runnable examples and exact profile limits, see the [local tool guide](https://github.com/adubinsky/devlish/blob/main/examples/local_tools/README.md) and [application guide](https://github.com/adubinsky/devlish/blob/main/docs/APPLICATION.md).

Typed JEV document evaluation uses the same `llm_complete` effect:

```text
Permissions:
  Call language models

Get batch from the caller with prompt "Which document batch should be checked?"
Send batch to JEV and save as evaluation
Respond with evaluation
```

JEV requires an authenticated, pinned model route through verified execution.
The ordinary harness/provider defaults cannot enable it. Separate Devlish policy
governs both the document batch sent to JEV and disclosure of its results.
See [JEV provider](JEV_PROVIDER.md) and the
[governed checklist example](../examples/jev_checklist/check.dvl).

### Clock and randomness (journaled)

```text
Permissions:
  Current time
  Randomness

Read the current unix time as now
Draw a random number between 0 and 1 as unit
Draw a random number between 1 and 6 as roll
```

These are declared effects so governed runs can journal and replay them.

## 3) Program Manifest (Permissions and Access)

A Devlish program can declare its required permissions, resource boundaries,
and allowed callers in a manifest header. The manifest appears at the top of
the file before the program body.

### Declaring permissions

```text
Permissions:
  Read files from "/inbox/"
  Write files to "/receipts/"
  HTTP requests
  Filesystem operations
  Call Gmail service
```

When a manifest with permissions is present, the VM enforces them at runtime.
An undeclared effect produces a "Permission denied" error. Programs without
a manifest remain unrestricted (backward compatible).

Available permission types:

| Permission | Syntax |
|------------|--------|
| Read files | `Read files` or `Read files from "<path>"` |
| Write files | `Write files` or `Write files to "<path>"` |
| HTTP requests | `HTTP requests` or `HTTP requests to "<domain>"` |
| Call language models | `Call language models` or `Call language models via "<provider>"` |
| Clock | `Current time` |
| Randomness | `Randomness` |
| Filesystem operations | `Filesystem operations` or `Filesystem operations on "<path>"` |
| External tools | `Run catalog tools` or `Run catalog tool "<id>"` |
| Service calls | `Call <ServiceName> service` |

Scoped permissions (with `from`, `to`, or `on`) restrict the effect to paths
starting with the given prefix. Unscoped permissions allow all paths.

### Declaring boundaries

```text
Boundaries:
  No writes outside "/Users/admin/Dropbox/Financials/"
```

Boundaries constrain where effects can reach.

### Declaring callers

```text
Callers:
  Any MCP client
```

Caller declarations are metadata for tooling and documentation. They compile
into the `.dvlc.json` package so the calling system can inspect them before
invocation.

### Declaring inputs

A program that receives runtime variables through `--input` JSON can declare
their names so tooling knows they are provided externally:

```text
inputs:
  latitude
  longitude
```

Each indented line names one expected input. The lint pass (see below) treats
declared inputs as bound, so a program driven entirely by `--input` no longer
produces spurious "used but never assigned" warnings for those names. Inputs
are documentation and lint hints only; they are not enforced at runtime.

### Compiled metadata

The manifest compiles into a `manifest` field in the `.dvlc.json` bytecode
package:

```json
{
  "manifest": {
    "permissions": [
      {"kind": "read_file", "scope": "/inbox/"},
      {"kind": "write_file", "scope": "/receipts/"}
    ],
    "boundaries": ["No writes outside \"/Users/admin/Dropbox/\""],
    "callers": ["Any MCP client"],
    "inputs": ["latitude", "longitude"]
  }
}
```

This allows MCP clients and other tooling to inspect what a program does
without running it.

## 4) Trigger Lines (Parsed as Metadata)

These are recognized by the parser:

```text
Every day at 9am:
Every Monday at 8am:
Every 2 hours:
When an Order is created:
```

Current behavior: triggers are parsed and reported as metadata for tooling/linting.

## 5) Class/Module Style Grammar (Advanced)

If the first non-comment line matches this pattern, Devlish uses class parsing:

```text
Module's Class Name:
Module's Class Name based on ParentModule's ParentClass:
```

Methods:

```text
calculate exposure using contract value and risk score:
  Set total exposure to contract value times risk score
  Return total exposure
```

Private methods:

```text
privately validate cap:
  cap is maximum allowed amount
  cap must be at most 1000000
  Return true
```

Use `Return` inside a method. It ends that call immediately. Only the program can use `Respond with` to finish the run.

## 6) Naming and Term Rules

- You can write human-readable multi-word names; Devlish normalizes to snake_case internally.
- **Lowercase articles (`a`, `an`, `the`) are stripped from multi-word names;
  capitalized articles are kept.** Capitalization is the intent signal: a
  lowercase article is filler and is dropped, but any capitalization (`A`,
  `An`, `The`) marks the word as an intentional part of the name and preserves
  it. So `Set the discount to X` assigns `discount` and `total for the
  year` becomes `total_for_year`, while `Set exhibit A to 1` keeps `exhibit_a`
  and `Set The Hague to 1` keeps `the_hague`. A name that is *only* an article
  (`a` used alone) is left as-is, and a name written with explicit underscores
  is treated as a single token and is never touched: `the_white_house` stays
  `the_white_house`. To keep a lowercase article as a literal part of a name,
  either capitalize it or join it with an underscore.
- Use `Set the discount to X` to assign a value. Use `equals` to compare values.
- **Strings are double-quoted only.** A single quote is never a string
  delimiter: apostrophes are ordinary English text (possessives,
  contractions), so `"the buyer's total"` needs no escaping and `'draft'` is
  not a string literal.
- **Possessives fold into names with `_` as the only connector.** In a name
  position (a `Set` target, a record field key), `salesperson's commission`
  becomes `salesperson_commission` and `owners' equity` becomes
  `owners_equity` (the possessive marker drops; a bare apostrophe like
  `o'brien` just drops). Read the value back with the plain phrasing:
  `salesperson commission`.
- **In expression position, `X's Y` is a module reference** (see Modules and
  Use). If `X` is not a `Use`d module, that is a compile error, not a silent
  null, so a typo like `maht's pi` fails loudly. To read a stored possessive
  name, use the apostrophe-free phrasing (`salesperson commission`).
- **Module values are read-only.** A `Set` target always folds to a local
  name, even when the owner is a `Use`d module: `Set math's pi to 5` binds a
  local `math_pi` and leaves the module's `math's pi` untouched.
- Capitalized proper nouns should be defined in `definitions` or be known built-ins/services/models.

Built-in terms include:
- `Host`
- `Document`
- `Email`
- `File`
- `System`

## 7) Recommended Authoring Pattern

Name the input, check the evidence, then return the result to the caller. A queue name in a response does not send a message.

## 8) Canonical Example

```text
Get invoice from the caller
Require invoice has fields amount, status
Require amount of invoice is present
If status of invoice equals "approved":
  Respond with amount of invoice
Respond with "Review required"
```

## 9) Credentials and Environment

Programs that use service adapters or external APIs need credentials. Devlish
provides a secure credential pipeline that never exposes secrets to program
variables.

### .env files

Create a `.env` file next to your `.dvl` program or in `~/.devlish/.env`:

```text
GMAIL_OAUTH_TOKEN=ya29.a0AfH6SM...
API_KEY=sk-proj-abc123
```

Resolution order (highest priority first):
1. CLI `--env` parameter
2. Program-local `.env` (same directory as the `.dvl` file)
3. Global `~/.devlish/.env`
4. System environment variables

### CLI override

```bash
devlish run program.dvl --env API_KEY=sk-test-123 --env DEBUG=true
```

`--env` is repeatable for multiple values.

### Security

Credentials flow through `HostEffects.resolve_credential()` to host
methods only. Programs cannot read credentials directly. Credentials
never appear in program output or checkpoint data.

## 10) Validation/Linting

Use:

```bash
devlish lint app/devlish/rules/contract_review.dvl
```

Add `--json` for machine-readable diagnostics.

**Errors** stop compilation. In particular, bracket characters (`[` `]`) are not
Devlish grammar and are rejected as hard errors in expression position, so a
line like `Set line_items to list of [1200, 450, 89]` fails with a message
pointing you to the `list of 1200, 450, 89` phrasing. (Brackets inside a quoted
string are fine.)

**Warnings** do not fail the lint (the file is still reported valid). Today the
linter warns when an identifier is referenced but never bound by any assignment,
`Get name from the caller`, import, loop variable, method parameter, defined term, or declared
`inputs:` entry (see the manifest section), which usually means a typo. Such a
name would otherwise evaluate to `null` silently. In `--json` output each
diagnostic carries a `severity` of `"warning"` (for these lint findings) or
`"error"` (for compile failures).
