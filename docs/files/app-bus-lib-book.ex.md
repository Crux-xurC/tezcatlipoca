# app/bus/lib/book.ex

run_table (tezcatl's D-run-table) without its panel: a book of lines sent one by one over the bus, the smallest id with an
empty status first. The books and templates are tezcatl's files as they are; `runner.ex` runs one at a time.

## D-book-facts

A status records only facts: `sent`, `done` (the wait went by with no key seen — not "it worked"), `send-failed`, `skip`,
`stop`, or a key whose prefix a line of the destination's output began with (`err` for `! ` by default). Nothing else is read
from the output. Why: the bus never interprets human-readable text (principle 6 in [structure](../structure.md)); a person
reads the book and decides.
