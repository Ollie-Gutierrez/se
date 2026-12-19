//! Questions routed by involvement per system of interest.

use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Involvement {
    Owner,
    Agents,
}

#[derive(Default)]
pub struct Router {
    modes: HashMap<String, Involvement>,
    questions: Vec<(u32, String, Involvement)>,
}

impl Router {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_involvement(&mut self, system: &str, how: Involvement) {
        self.modes.insert(system.to_string(), how);
    }
    /// Raise a question in a system; returns its id.
    pub fn raise(&mut self, system: &str, _text: &str) -> u32 {
        let how = self.modes.get(system).copied().unwrap_or(Involvement::Owner);
        let id = self.questions.len() as u32 + 1;
        self.questions.push((id, system.to_string(), how));
        id
    }
    /// Question ids waiting on the owner.
    pub fn waiting_on_owner(&self) -> Vec<u32> {
        self.questions.iter().filter(|q| q.2 == Involvement::Owner).map(|q| q.0).collect()
    }
    /// Whether work in the system can continue.
    pub fn can_proceed(&self, system: &str) -> bool {
        !self.questions.iter().any(|q| q.1 == system && q.2 == Involvement::Owner)
    }
}

#[derive(Default)]
pub struct Elicitation {
    questions: Vec<(String, Option<String>)>,
    needs: Vec<(u32, String)>,
    played: HashSet<u32>,
    validated: HashSet<u32>,
}

impl Elicitation {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn ask(&mut self, text: &str) -> u32 {
        self.questions.push((text.to_string(), None));
        self.questions.len() as u32
    }
    pub fn answer(&mut self, question: u32, text: &str) {
        if let Some(q) = (question as usize).checked_sub(1).and_then(|i| self.questions.get_mut(i)) {
            q.1 = Some(text.to_string());
        }
    }
    /// Record a need from an answered question; returns need id.
    pub fn record_need(&mut self, question: u32, text: &str) -> Result<u32, String> {
        let answered =
            (question as usize).checked_sub(1).and_then(|i| self.questions.get(i)).is_some_and(|q| q.1.is_some());
        if !answered {
            return Err(format!("question {question} has no answer"));
        }
        self.needs.push((question, text.to_string()));
        Ok(self.needs.len() as u32)
    }
    /// Question a need traces to.
    pub fn traces_to(&self, need: u32) -> Option<u32> {
        (need as usize).checked_sub(1).and_then(|i| self.needs.get(i)).map(|n| n.0)
    }
    pub fn play_back(&mut self, need: u32) -> String {
        self.played.insert(need);
        (need as usize).checked_sub(1).and_then(|i| self.needs.get(i)).map(|n| n.1.clone()).unwrap_or_default()
    }
    pub fn validate(&mut self, need: u32) -> Result<(), String> {
        if !self.played.contains(&need) {
            return Err(format!("need {need} not played back"));
        }
        self.validated.insert(need);
        Ok(())
    }
    pub fn is_validated(&self, need: u32) -> bool {
        self.validated.contains(&need)
    }
}
