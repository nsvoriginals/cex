use super::event::Event;

#[derive(Debug)]
pub struct EventBus {
    pub events: Vec<Event>,
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            events: Vec::new(),
        }
    }

    pub fn publish(&mut self, event: Event) {
        self.events.push(event);
    }

    pub fn drain(&mut self) -> Vec<Event> {
        self.events.drain(..).collect()
    }
}