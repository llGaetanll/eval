//! What `eval!` itself does, said as the conversations a counter can have.

mod machine;

use eval::eval;
use machine::Action;
use machine::Counter;
use machine::Event;

#[test]
fn a_batch_is_one_turn() {
    let mut counter = Counter::default();

    eval!(&mut counter,
        < Event::Bumped { by: 1 },
        < Event::Bumped { by: 2 },
        > Action::Render { .. },

        < Event::Bumped { by: 1 },
        > Action::Render { .. },
    );

    assert_eq!(counter.count(), 4, "every event in a batch lands");
}

#[test]
fn a_pattern_may_carry_a_block() {
    let mut counter = Counter::default();

    eval!(&mut counter,
        < Event::Bumped { by: 7 },
        > Action::Render { label } => {
            assert_eq!(label, "count is 7");
        },
    );
}

#[test]
fn an_action_can_be_pinned_whole() {
    let mut counter = Counter::default();

    eval!(&mut counter,
        < Event::SaveRequested,
        < Event::Bumped { by: 3 },
        > Action::Save { count } => {
            assert_eq!(*count, 3, "the batch lands before the save goes out");
        },
        > @r#"Render { label: "count is 3" }"#,

        < Event::Saved,
        > Action::Render { .. },
    );
}

#[test]
#[should_panic(expected = "batch 2 produced 1 actions, expected 0")]
fn a_batch_with_no_actions_asserts_silence() {
    let mut counter = Counter::default();

    eval!(&mut counter,
        < Event::Bumped { by: 1 },
        > Action::Render { .. },

        < Event::Bumped { by: 1 },
    );
}

#[test]
#[should_panic(expected = "batch 1, action 1: expected `Action::Save { .. }`")]
fn a_mismatch_names_the_pattern() {
    let mut counter = Counter::default();

    eval!(&mut counter,
        < Event::Bumped { by: 1 },
        > Action::Save { .. },
    );
}

#[test]
#[should_panic(expected = r#"got `Render { label: "count is 1" }`"#)]
fn a_pin_prints_both_sides() {
    let mut counter = Counter::default();

    eval!(&mut counter,
        < Event::Bumped { by: 1 },
        > @r#"Render { label: "count is 2" }"#,
    );
}
