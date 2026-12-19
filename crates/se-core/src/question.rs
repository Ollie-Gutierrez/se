//! Questions routed by involvement per system of interest (stub).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Involvement {
    Owner,
    Agents,
}

#[derive(Default)]
pub struct Router;

impl Router {
    pub fn new() -> Self {
        Router
    }
    pub fn set_involvement(&mut self, _system: &str, _how: Involvement) {
        unimplemented!()
    }
    /// Raise a question in a system; returns its id.
    pub fn raise(&mut self, _system: &str, _text: &str) -> u32 {
        unimplemented!()
    }
    /// Question ids waiting on the owner.
    pub fn waiting_on_owner(&self) -> Vec<u32> {
        unimplemented!()
    }
    /// Whether work in the system can continue.
    pub fn can_proceed(&self, _system: &str) -> bool {
        unimplemented!()
    }
}

#[derive(Default)]
pub struct Elicitation;

impl Elicitation {
    pub fn new() -> Self {
        Elicitation
    }
    pub fn ask(&mut self, _text: &str) -> u32 {
        unimplemented!()
    }
    pub fn answer(&mut self, _question: u32, _text: &str) {
        unimplemented!()
    }
    /// Record a need from an answered question; returns need id.
    pub fn record_need(&mut self, _question: u32, _text: &str) -> Result<u32, String> {
        unimplemented!()
    }
    /// Question a need traces to.
    pub fn traces_to(&self, _need: u32) -> Option<u32> {
        unimplemented!()
    }
    pub fn play_back(&mut self, _need: u32) -> String {
        unimplemented!()
    }
    pub fn validate(&mut self, _need: u32) -> Result<(), String> {
        unimplemented!()
    }
    pub fn is_validated(&self, _need: u32) -> bool {
        unimplemented!()
    }
}
