# eval

`eval!` — the macro state machines are tested with. One copy, here, for every
project that has one.

A state machine test is a conversation: events go in, actions come out, more
events go in. Written by hand that is a wall of `Vec::new()`, entry point calls
and index arithmetic, and the shape of the conversation is the thing that gets
lost.

```rust
eval!(&mut state,
    < EventUi::Started,
    > Action::ToProbe { action: ActionProbe::Sample { what: Probe::Wifi } },
    > Action::ToUi { action: ActionUi::Render { .. } },

    < EventUi::MenuToggled { menu: MenuId::Wifi },
    < EventUi::MenuToggled { menu: MenuId::Bt },
    > Action::ToUi { action: ActionUi::Render { .. } },
);
```

`<` is an event going in, `>` is an action expected out.

## Using it

```toml
[dev-dependencies]
eval = { git = "https://github.com/llGaetanll/eval" }
```

```rust
use eval::eval;
```

The machine it drives needs the two entry points a machine has:

```rust
pub fn handle_events(&mut self, events: &[Event]);
pub fn emit_actions(&mut self, actions: &mut Vec<Action>);
```

A batch lands with one `handle_events` call and is drained with one
`emit_actions` call after it. Nothing else is required of the machine — no
`PartialEq`, no `Clone`, no test-only door into its state.

## The syntax

**Adjacent events are one batch.** A run of `<` lines goes into a single
`handle_events` call, and the `>` lines after them are exactly what that batch
must produce — in order, nothing extra, nothing missing. A `<` after a `>`
starts the next batch. That is what lets a test say *these two clicks land
together* as opposed to *one, then the other*, which is usually the difference
between the bug and the fix.

**A trailing batch with no `>` asserts silence.** Zero expected actions is a
real assertion: the events were accepted and the machine deliberately did
nothing. It only reads that way at the end, though — since a `<` joins the open
batch, mid-block silence has to be its own `eval!`.

**The `>` lines are patterns, not values.** Wildcards cover whatever the test
does not care about:

```rust
> Action::ToProbe { action: ActionProbe::Sample { .. } }
```

This is the load-bearing part. The macro expands to a pattern match, and
pattern matching needs no trait at all — which is how events and actions stay
free of an equality bound that would otherwise spread through every type they
touch.

**A `>` line starting with `@` pins the whole action instead**, as a raw string
compared against its `{:?}`:

```rust
> @r#"ToProbe { action: Sample { what: Wifi } }"#,
```

A pattern cannot reach a value: it cannot compare a `String` to a sentence or
say that a countdown reads `Resend in 0:18`. Use `@` where a value is the claim
and a pattern where the shape is; most tests use both. `Debug` prints variants
unqualified, so the string reads `ToProbe { … }` where the pattern would say
`Action::ToProbe { … }`. The way to write one is to put in `@r#""#`, run the
test, and paste back what it says it got — after reading it, since what it got
may be the bug.

**A `>` line may bind and carry a block**, which runs when the action matches:

```rust
> Action::ToUi {
    action: ActionUi::Render {
        screen: ViewScreen::Ledger { view: ledger },
        ..
    },
} => {
    assert_eq!(rows(ledger).len(), 2, "the Uber is filtered out");
},
```

This is what an action too large to pin uses. The pattern takes out the one part
the test is about, the block says the one thing about it, and the rest is
neither written down nor asserted. A block ends the line on its own brace, so
the comma after one is as optional as it is on a `match` arm.

## How it is built

A proc macro, a couple of hundred lines, and the decisions are small enough to
be worth knowing because each one shows up in a failure message:

- **Parsing.** `<` parses the rest of the line as an expression, `>` as a
  pattern (`Pat::parse_multi_with_leading_vert`), unless it is followed by `@`,
  which parses a string literal. Parsing the sides differently is the whole
  trick: an event is a value you construct, an action is a pattern you match or
  a text you pin.
- **Batching happens at parse time.** A `<` on a batch that already has actions
  closes it and opens a new one. No runtime bookkeeping.
- **Count first, then patterns.** Each batch asserts the action count before any
  pattern check, so a missing or extra action reports as *that*, rather than as
  a mismatch three lines further down.
- **One check per action, written out.** The checks are unrolled rather than
  looped so a failure can name the batch, the position, the pattern source and
  the pretty-printed value of what actually arrived. A `@` line prints both
  strings instead — one action is one line, both in the test and in the message.
- **Tidy the pattern text.** Stringifying a token stream puts a space around
  every token and breaks long patterns over lines, so a message would read
  `Action :: ToUi { action : … }`. A few string replacements fix it. Cosmetic,
  and it is the only thing anyone reads when a test breaks.

## The rules around it

How to *write* these tests — one `eval!` per test holding the whole
conversation, every event written out in full, nothing searching the action
list, no snapshots — is the `state-machines` skill, under
`references/testing.md`. This repo is the macro; that is the practice.

`tests/eval.rs` drives a counter small enough to read in one sitting, and is
where a change to the macro gets its test.
