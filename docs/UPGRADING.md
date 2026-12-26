# Upgrade a Devlish procedure

This language update breaks source compatibility. Upgrade the compiler, runtime and scripts together. Save the previous source, compiled package, release records, policy and runtime digest before you start. A version label alone cannot identify this change.

## Translate the instruction

| Earlier form | Current form |
| --- | --- |
| `Ask "Amount?" as amount` | `Get amount from the caller with prompt "Amount?"` |
| `Print amount` | `Show amount` |
| `total equals amount` or `Alias amount as total` | `Set total to amount` |
| `If total is 10:` | `If total equals 10:` |
| `If total >= 10:` | `If total is at least 10:` |
| `If total != 10:` | `If total is not 10:` |
| `Set total to invoice.amount` | `Set total to amount of invoice` |
| `Load notice.txt as document` | `Read text from "notice.txt" as document` |
| `Document must contain payment terms` | `Require document contains "payment terms"` |
| `Extract amount and save as total` | `Set total to amount of document` after a JSON read |
| `If names contains name:` for a list | `If name is in names:` |
| `Set open to filter rows where status equals "open"` | `Find all matches for row in rows where status of row equals "open" and save as open` |
| `Set first to find rows where amount > 0` | `Find the first match for row in rows where amount of row is greater than 0 and save as first` |
| `code must match "A*"` | `code must match the wildcard "A*"` |
| `If code matches pattern "^A":` | `If code matches the pattern "^A":` |
| `Add row to rows` | `Append row to rows` |
| `Set total to x + y` | `Add x to y and save as total` for numbers |
| `Set label to "ID " plus id` | `Set label to format "ID {}" with id` |
| `Set packet to header plus body` for bytes | `Set packet to join bytes header with body` |
| `Set due to add 2 days to start` | `Set due to the date 2 days after start` |
| `length of text` and `count from 1 to 3` | `byte length of text` and `integers from 1 to 3` |
| `respond with total` in a method | `Return total` |
| `Expect total equals 10 as "total"` | `Record whether total equals 10 as "total"` |
| `Get the url at url as result` | `HTTP GET url as result` |
| `Get file info for path as info` | `Read file information for path as info` |
| `Get the current ISO time as now` | `Read the current ISO time as now` |
| `Get a random number between 1 and 6 as roll` | `Draw a random number between 1 and 6 as roll` |
| `Write note to path` | `Overwrite note to file path` only when replacement is intended |
| `Checkpoint "Review"` | `Pause for "Review"` |
| `Use the operator's default decision because "Review"` | `Defer to the operator's default decision because "Review"` |

Keep `Respond with` for the final program result. A method returns immediately, including inside a recovery block. If an old procedure used `Route`, decide who delivers the work. Returning a queue name gives the caller a choice. Delivery requires a separately authorized action.

## Verify the decisions

1. Inventory source, imports, callers, fixtures, policies and generated packages. Keep archived runs intact. Preserve external JSON keys, file paths and tool identifiers.
2. Validate and lint each entry point. Compile from the application directory and inspect `devlish describe`. Compare input names, result shapes, dependencies and effects with the previous package. Check file modes and destination scopes even when the effect names match.
3. Exercise positive and negative fixtures in the admitted test environment. Cover null, empty lists, blank text, false, zero, exact bounds, invalid numbers and missing document evidence. For a reviewed target with no evidence, expect “missing”. An unreviewed target stays “not-reviewed”. Check that `Record whether` records failure, `Require` interrupts the procedure and `If` chooses the intended branch.
4. Test method returns, host responses, denied writes, policy deferral and replay. Verify that no step after a return runs in that method. Confirm that a pause ends the run. Repeating a run can repeat effects.
5. Rebuild and pin the native or browser runtime with its compiler. Recompile every dependent package. Have the authorized release process verify the new digests, signatures, policy, permissions and budgets. Keep existing denials in place. Never reuse an old admission for changed bytes.
6. Start with one read-only procedure. Compare its result and durable execution record before enabling writes. If a check fails, stop the rollout and restore the previously approved runtime and package together. Reconcile completed effects before retrying.
