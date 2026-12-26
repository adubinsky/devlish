# Lesson 0.3: Input, Work, And Output

Last updated: 2026-03-23
Status: Current lesson.

## Purpose

Teach the beginner mental model that every program receives something, does
work, and produces a result.

## Learning Goals

- name the input of a Devlish program
- describe the work a program performs
- identify the output or effect

## Vocabulary

- input
- process
- output
- effect

## First Example

Use this workflow:

```text
Read JSON from "docs/course/00-getting-started/examples/03_review_packet.json" as Document

Set review_status to review status of document

If review_status equals "approved"
  Respond with:
    queue: "approved_queue"
    value: document
Otherwise
  Respond with:
    queue: "manual_review_queue"
    value: document
```

Open the files here:
- [03_route_review_packet.dvl](examples/03_route_review_packet.dvl#L1)
- [03_review_packet.json](examples/03_review_packet.json#L1)

## Big Idea

The caller receives the queue name and the document. The caller controls delivery.

Many programs can be explained with three questions:

1. What goes in?
2. What work happens?
3. What comes out?

That is what “input, work, and output” means.

## Run It

```bash
./bin/devlish run docs/course/00-getting-started/examples/03_route_review_packet.dvl --debug
```

## Input

The input is a JSON record.

It contains the review status the program needs.

## Work

The work is:
- finding the review status
- storing it as `review_status`
- comparing it to `"approved"`

## Output

The result includes the selected queue.
- `approved_queue` when the status is approved
- `manual_review_queue` otherwise

## Line By Line

### `Read JSON from "packet.json" as Document`

This gives the program its input.

### `Set review_status to review status of document`

This pulls one useful value out of the input and remembers it.

### `If review_status equals "approved"`

This asks a question.

### `queue: "approved_queue"`

This is one possible result.

### `Otherwise`

This means “if the earlier condition was not true.”

### `queue: "manual_review_queue"`

This is the other possible result.

## Practice

1. Change the review status in the text file from `approved` to `pending`.
2. Run the program again.
3. Explain what changed in the output.
