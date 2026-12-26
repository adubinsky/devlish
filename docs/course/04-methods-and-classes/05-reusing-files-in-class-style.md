# Reuse a workflow in a class method

Import a workflow fragment inside the method that needs its values. A top-level class import does not load inherited methods.

## Example 1: Shared Workflow Logic Inside A Method

Shared file:
- [05_shared_review_logic.dvl](examples/05_shared_review_logic.dvl#L1)

Class file:
- [05_reusing_workflow_fragments_in_class.dvl](examples/05_reusing_workflow_fragments_in_class.dvl#L1)

Class file contents:

```text
Operations's Invoice Reviewer:
  review invoice:
    Import 05_shared_review_logic.dvl
    Return final_label
```

Shared file contents:

```text
Set review_threshold to 1000
Set final_label to "needs_review"
```

## How To Run It

```bash
./bin/devlish run docs/course/04-methods-and-classes/examples/05_reusing_workflow_fragments_in_class.dvl --method review_invoice --args '[]'
```

## What Happens

1. The method imports the shared logic file.
2. The shared file creates values like `review_threshold` and `final_label`.
3. The method then responds with one of those imported values.

This is useful when several methods need the same setup logic.

## Use a second fragment

Open [the invoice reviewer](examples/06_importing_class_files.dvl). Its method imports [the review label](examples/06_review_base.dvl) and returns "ready". Change the label in the fragment and check the method result again.
