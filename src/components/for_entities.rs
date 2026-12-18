use super::*;
use crate::containers::*;

#[derive(Debug, PartialEq)]
pub struct DecisionsReady {
    pub values: Vec<usize>
}

impl DecisionsReady {
    pub fn initialize(capacity: usize) -> DecisionsReady {
        DecisionsReady { values: Vec::with_capacity(capacity) }
    }

    pub fn add(&mut self, e_id: usize) { self.values.push(e_id) }
}
