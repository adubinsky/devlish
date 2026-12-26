# Lesson 3.6: Controlling Loops

Last updated: 2026-03-25
Status: Current lesson.

## Purpose

Teach beginners how a loop can skip one item or stop early.

## Learning Goals

- use `Start next iteration` to skip the rest of one loop pass
- use `Stop loop` to stop a loop completely
- explain why some items are processed and others are not

## Vocabulary

- loop
- Start next iteration
- Stop loop
- skip
- stop

## Example Program

File:
- [07_loop_control.dvl](examples/07_loop_control.dvl#L1)

```text
Set statuses to list of approved, pending, rejected, and archived

For each status in statuses:
  If status equals "pending"
    Start next iteration
  If status equals "rejected"
    Stop loop
  Show status
```

## How To Run It

```bash
./bin/devlish run docs/course/03-repetition-and-collections/examples/07_loop_control.dvl
```

## What Each Line Means

`Set statuses to list of approved, pending, rejected, and archived`
Creates a list of four values.

`For each status in statuses:`
Starts a loop that will look at each status one at a time.

`If status equals "pending"`
Checks whether the current status is `pending`.

`Start next iteration`
Skips the rest of this loop pass and moves to the next status.

`If status equals "rejected"`
Checks whether the current status is `rejected`.

`Stop loop`
Stops the loop completely. Nothing after that item is processed.

`Show status`
Shows the current status if it was not skipped and did not stop the loop first.

## Expected Result

The program prints:

```text
approved
```

Why only `approved` prints:
- `approved` is printed
- `pending` is skipped by `Start next iteration`
- `rejected` stops the loop with `Stop loop`
- `archived` is never reached

## Why This Matters

Some programs need more than a simple loop.

They may need to:
- ignore one item
- stop once they have found what they need

That is what `Start next iteration` and `Stop loop` let you express clearly.

## Try This

1. Change `pending` to `archived` in the first condition. What changes?
2. Remove the `Stop loop` line and run the file again.
3. Add another `Show "done checking"` after the loop and notice when it runs.

## Check Yourself

1. What is the difference between `Start next iteration` and `Stop loop`?
2. Does `Start next iteration` stop the whole loop?
3. Why does `archived` never print in this example?

## Related Lessons

- [01-what-repetition-means.md](01-what-repetition-means.md#L1)
- [03-transforming-collections.md](03-transforming-collections.md#L1)
- [05-changing-lists.md](05-changing-lists.md#L1)
