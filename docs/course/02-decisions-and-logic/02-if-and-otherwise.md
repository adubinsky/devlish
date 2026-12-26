# Lesson 2.2: If And Otherwise

Last updated: 2026-03-23
Status: Current lesson.

## Purpose

Teach how a program chooses one path or another.

## Learning Goals

- read an `If` block
- explain when the `Otherwise` block runs
- predict the outcome of a small branching program

## Vocabulary

- condition
- branch
- if
- otherwise

## First Example

```text
Set invoice_amount to 1200
Set decision to "approved"

If invoice_amount is at least 1000
  Set decision to "needs review"
Otherwise
  Set decision to "approved"
```

Open the example file here:
- [02_if_and_otherwise.dvl](examples/02_if_and_otherwise.dvl#L1)

## Big Idea

An `If` block means:

"Only do these lines when the condition is true."

An `Otherwise` block means:

"Do these lines when the condition was not true."

## Run It

```bash
./bin/devlish run docs/course/02-decisions-and-logic/examples/02_if_and_otherwise.dvl --debug
```

## Line By Line

### `Set decision to "approved"`

Start with a default answer.

### `If invoice_amount is at least 1000`

Ask a question.

### `Set decision to "needs review"`

Use this answer when the condition is true.

### `Otherwise`

Use a different path when the condition is false.

## Practice

1. Change `invoice_amount` to `900`.
2. Predict the new decision.
3. Run the file and compare the result to your prediction.
