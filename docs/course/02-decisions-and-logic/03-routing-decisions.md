# Lesson 2.3: Routing Decisions

Last updated: 2026-03-23
Status: Current lesson.

## Purpose

Show that decisions in code can send work to different destinations.

## Learning Goals

- connect a condition to an outcome
- route one item to different destinations based on a comparison

## Vocabulary

- route
- destination
- decision
- outcome

## First Example

```text
Read JSON from "docs/course/02-decisions-and-logic/examples/03_review_route_packet.json" as Document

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
- [03_routing_decisions.dvl](examples/03_routing_decisions.dvl#L1)
- [03_review_route_packet.json](examples/03_review_route_packet.json#L1)

## Big Idea

The caller receives the queue name and the document. The caller controls delivery.

A route is one kind of program output.

The procedure names the queue. Delivery is a separate action.

## Run It

```bash
./bin/devlish run docs/course/02-decisions-and-logic/examples/03_routing_decisions.dvl --debug
```

## What Happens

The program:
1. loads the packet
2. finds the review status
3. checks whether it is approved
4. chooses a route

## Practice

1. Change the review status in the text file from `approved` to `pending`.
2. Run the file again.
3. Explain why the route changed.
