//! A machine small enough to read, so the tests are about `eval!` and not
//! about it: a counter that renders after every batch and saves once it is
//! asked to.

#[derive(Debug)]
pub enum Event {
    Bumped { by: i32 },
    SaveRequested,
    Saved,
}

#[derive(Debug)]
pub enum Action {
    Render { label: String },
    Save { count: i32 },
}

#[derive(Default)]
pub struct Counter {
    count: i32,
    saving: bool,
    actions: Vec<Action>,
}

impl Counter {
    pub fn handle_events(&mut self, events: &[Event]) {
        for event in events {
            match event {
                Event::Bumped { by } => self.count += by,
                Event::SaveRequested => self.saving = true,
                Event::Saved => self.saving = false,
            }
        }

        if self.saving {
            self.actions.push(Action::Save { count: self.count });
        }

        self.actions.push(Action::Render {
            label: format!("count is {}", self.count),
        });
    }

    pub fn emit_actions(&mut self, actions: &mut Vec<Action>) {
        actions.append(&mut self.actions);
    }

    pub fn count(&self) -> i32 {
        self.count
    }
}
