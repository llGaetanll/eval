//! `eval!` — the way a state machine is tested.
//!
//! A state machine test is a conversation: events go in, actions come out,
//! more events go in. Written by hand that is a wall of `Vec::new()`, entry
//! point calls and index arithmetic, and the shape of the conversation is the
//! thing that gets lost.
//!
//! ```ignore
//! eval!(&mut state,
//!     < EventUi::Started,
//!     > Action::ToProbe { action: ActionProbe::Sample { what: Probe::Wifi } },
//!     > Action::ToUi { action: ActionUi::Render { .. } },
//!
//!     < EventUi::MenuToggled { menu: MenuId::Wifi },
//!     < EventUi::MenuToggled { menu: MenuId::Bt },
//!     > Action::ToUi { action: ActionUi::Render { .. } },
//! );
//! ```
//!
//! `<` is an event going in, `>` is an action expected out.
//!
//! # The machine it drives
//!
//! The first argument is the machine, as `&mut something`, and it must have
//! the two entry points a machine has:
//!
//! ```ignore
//! pub fn handle_events(&mut self, events: &[Event]);
//! pub fn emit_actions(&mut self, actions: &mut Vec<Action>);
//! ```
//!
//! A batch lands with one `handle_events` call and is drained with one
//! `emit_actions` call after it.
//!
//! # Batching
//!
//! A run of adjacent `<` lines is one batch: they all reach `handle_events`
//! before the actions are asked for, and the `>` lines after them are exactly
//! what that batch must produce — in order, nothing extra, nothing missing. A
//! `<` after a `>` starts the next batch. That is what lets a test say *these
//! two clicks land together* as opposed to *one, then the other*.
//!
//! A trailing batch with no `>` asserts silence: the events were accepted and
//! the machine deliberately did nothing.
//!
//! # What a `>` line can say
//!
//! **A pattern**, which is the usual case, so `..` and `_` cover whatever the
//! test has no opinion about:
//!
//! ```ignore
//! > Action::ToProbe { action: ActionProbe::Sample { .. } }
//! ```
//!
//! This is the load-bearing part: the macro expands to a pattern match, and
//! pattern matching needs no trait at all, which is how events and actions
//! stay free of a `PartialEq` bound that would spread through every type they
//! touch.
//!
//! **A pinned value**, after an `@`, as a string compared against the action's
//! `{:?}`:
//!
//! ```ignore
//! > @r#"ToProbe { action: Sample { what: Wifi } }"#,
//! ```
//!
//! A pattern cannot reach a value — it cannot say that a countdown reads
//! `Resend in 0:18`. `Debug` prints variants unqualified, so the pin reads
//! `ToProbe { … }` where the pattern would say `Action::ToProbe { … }`.
//!
//! **A pattern carrying a block**, after `=>`, which runs with the pattern's
//! bindings in scope when the action matches:
//!
//! ```ignore
//! > Action::ToUi {
//!     action: ActionUi::Render {
//!         screen: ViewScreen::Ledger { view: ledger },
//!         ..
//!     },
//! } => {
//!     assert_eq!(rows(ledger).len(), 2, "the Uber is filtered out");
//! },
//! ```
//!
//! That is what an action too large to pin uses: the pattern takes out the one
//! part the test is about, the block says the one thing about it, and the rest
//! is neither written down nor asserted. A block ends the line on its own
//! brace, so the comma after it is as optional as it is on a `match` arm.
//!
//! The rules for writing these tests — one `eval!` per test, every event
//! written out in full, nothing searching the action list — are in the
//! `state-machines` skill, under `references/testing.md`.

use proc_macro::TokenStream;
use quote::quote;
use syn::Block;
use syn::Expr;
use syn::LitStr;
use syn::Pat;
use syn::Token;
use syn::parse::Parse;
use syn::parse::ParseStream;
use syn::parse_macro_input;

/// What a `>` line says about one action.
enum Expected {
    /// `> Action::ToUi { .. }`, and the block after `=>` if the line carried
    /// one.
    ///
    /// Boxed because a `Pat` is two orders of magnitude larger than the other
    /// variant, and a parse tree is built once and never in a hot path.
    Shape(Box<Pat>, Option<Box<Block>>),

    /// `> @"ToUi { … }"` — the text an action's `{:?}` must equal.
    Debug(LitStr),
}

/// A run of events and the actions they must produce.
struct Batch {
    events: Vec<Expr>,
    actions: Vec<Expected>,
}

struct Eval {
    /// The machine, as `&mut something`.
    state: Expr,
    batches: Vec<Batch>,
}

impl Parse for Eval {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let state: Expr = input.parse()?;
        input.parse::<Token![,]>()?;

        let mut batches: Vec<Batch> = Vec::new();

        while !input.is_empty() {
            if input.peek(Token![<]) {
                input.parse::<Token![<]>()?;
                let event: Expr = input.parse()?;

                // An event after an action starts the next batch. That is the
                // whole of the batching logic, and it happens here rather than
                // at runtime.
                let open = matches!(batches.last(), Some(batch) if batch.actions.is_empty());

                if !open {
                    batches.push(Batch {
                        events: Vec::new(),
                        actions: Vec::new(),
                    });
                }

                match batches.last_mut() {
                    Some(batch) => batch.events.push(event),
                    None => unreachable!("a batch was just pushed"),
                }
            } else if input.peek(Token![>]) {
                input.parse::<Token![>]>()?;

                let action = if input.peek(Token![@]) {
                    input.parse::<Token![@]>()?;

                    Expected::Debug(input.parse()?)
                } else {
                    // A pattern rather than an expression, so `..` and `_` work.
                    let pattern = Pat::parse_multi_with_leading_vert(input)?;

                    let then = if input.peek(Token![=>]) {
                        input.parse::<Token![=>]>()?;

                        Some(Box::new(input.parse::<Block>()?))
                    } else {
                        None
                    };

                    Expected::Shape(Box::new(pattern), then)
                };

                match batches.last_mut() {
                    Some(batch) => batch.actions.push(action),
                    None => {
                        return Err(input.error("an action needs at least one `<` event first"));
                    }
                }
            } else {
                return Err(input.error("expected `<` for an event or `>` for an action"));
            }

            if input.is_empty() {
                break;
            }

            // A block ends the line on its own brace, so the comma after one is
            // as optional as it is on a `match` arm.
            if input.peek(Token![,]) {
                input.parse::<Token![,]>()?;
            }
        }

        Ok(Eval { state, batches })
    }
}

/// Drive a state machine and check what it does. See the module docs.
#[proc_macro]
pub fn eval(input: TokenStream) -> TokenStream {
    let Eval { state, batches } = parse_macro_input!(input as Eval);

    let steps = batches.iter().enumerate().map(|(i, batch)| {
        let events = &batch.events;
        let batch_number = i + 1;
        let expected = batch.actions.len();

        // One check per action, in order. Written out rather than looped so a
        // failure names the batch, the position, and what did not match.
        let checks = batch.actions.iter().enumerate().map(|(j, action)| {
            let position = j + 1;

            match action {
                Expected::Shape(pattern, then) => {
                    // `quote` puts a space around every token and breaks a long
                    // pattern over lines, so the pattern in a failure message
                    // would read `Action :: ToUi { action : … }` across three of
                    // them. Tightening it costs nothing and the message is the
                    // only thing anyone sees when a test breaks.
                    let written = quote!(#pattern)
                        .to_string()
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .replace(" :: ", "::")
                        .replace(" : ", ": ")
                        .replace(" , ", ", ");

                    let matched = match then {
                        // The bindings are the point: whatever the pattern took
                        // out of the action is what the block asserts on.
                        Some(block) => quote!(#pattern => #block),
                        None => quote!(#pattern => {}),
                    };

                    quote! {
                        match __actions.get(#j) {
                            Some(__action) => match __action {
                                #matched
                                _ => panic!(
                                    "batch {}, action {}: expected `{}`, got {:#?}",
                                    #batch_number,
                                    #position,
                                    #written,
                                    __action,
                                ),
                            },
                            None => unreachable!("the count was checked first"),
                        }
                    }
                }

                // `{:?}` rather than `{:#?}`: one action is one line, both in
                // the test and in the message a failure prints.
                Expected::Debug(written) => quote! {
                    match __actions.get(#j) {
                        Some(__action) => {
                            let __shown = ::std::format!("{:?}", __action);

                            assert!(
                                __shown == #written,
                                "batch {}, action {}:\n    expected `{}`\n         got `{}`",
                                #batch_number,
                                #position,
                                #written,
                                __shown,
                            );
                        }
                        None => unreachable!("the count was checked first"),
                    }
                },
            }
        });

        quote! {
            {
                let __events = ::std::vec![#(#events),*];

                let mut __actions = ::std::vec::Vec::new();

                // The whole batch lands before anything is asked of the
                // machine, which is the point of writing tests this way.
                __eval_state.handle_events(&__events);
                __eval_state.emit_actions(&mut __actions);

                // Checked before the patterns so that a missing or extra action
                // reports as that, rather than as a mismatch three lines down.
                assert_eq!(
                    __actions.len(),
                    #expected,
                    "batch {} produced {} actions, expected {}: {:#?}",
                    #batch_number,
                    __actions.len(),
                    #expected,
                    __actions,
                );

                #(#checks)*
            }
        }
    });

    let expanded = quote! {
        {
            let __eval_state = #state;

            #(#steps)*
        }
    };

    expanded.into()
}
