# Devlish design charter

A Devlish procedure must be understandable to a person who knows the work, even if that person has never learned to program.

Each procedural verb must have one meaning. A reader should never need to know the data type to understand the instruction.

Use `Add` to calculate a sum. Use `Append` to put an item at the end of a list or text at the end of a file.

The same condition must produce the same answer wherever it appears. The instruction determines what happens with that answer.

Read each step aloud. A reviewer should be able to tell what happens, when it happens, and where the result goes. Put the condition before the action. Name the thing being checked. Give each decision a reason.

Use one spelling for each instruction. Keep exact names for external fields, tools and files. State how to round a number when rounding affects the result.

The procedure is the executable source of the skill. Its declarations supply the manual. A reviewer can inspect that manual without running the procedure.

Keep authority with the host. The host verifies admission, checks permissions and policy, enforces limits and records execution. A policy can defer to the operator. A pause must identify what the procedure needs to continue.

See the [language reference](LANGUAGE_REFERENCE.md) and the [execution boundary](EXECUTION_BOUNDARY.md).
