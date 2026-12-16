pub mod for_entities;

use crate::containers::*;
use crate::data::*;
use for_entities::*;
use std::collections::HashMap;

pub trait ComponentData<'a, T, U> where
    T: 'a + Clone,
    U: ByEid<'a, T>
{
    fn by_eid(&self) -> &U;
    fn mut_by_eid(&mut self) -> &mut U;
    fn component_type() -> ComponentType;

    fn add(&mut self, e_id: usize, value: T) -> ComponentType {
        self.mut_by_eid().add_or_replace(e_id, value);
        Self::component_type()
    }
}

pub trait AssociatedComponentType {
    fn associated() -> ComponentType;
}

impl<'a, T, U> ComponentData<'a, T, U> for U
where
    T: 'a + Clone,
    U: ByEid<'a, T> + AssociatedComponentType
{
    fn by_eid(&self) -> &U { &self }
    fn mut_by_eid(&mut self) -> &mut U { self }
    fn component_type() -> ComponentType { U::associated() }
}

#[derive(Debug, PartialEq)]
pub struct ComponentMaps {
    pub coords: HashMap<usize, Coordinates>,
    pub blocking: HashMap<usize, BlockingType>,
    pub decision_timers: HashMap<usize, Timer>,
    pub ais: HashMap<usize, Ai>,
    pub states: HashMap<usize, u32>,
    pub renders: HashMap<usize, Render>,
    pub owner: HashMap<usize, usize>,
    pub alignments: HashMap<usize, AlignmentType>,
    pub healths: HashMap<usize, i32>
}

impl ComponentMaps {
    pub fn new() -> ComponentMaps {
        ComponentMaps {
            coords: HashMap::new(),
            blocking: HashMap::new(),
            decision_timers: HashMap::new(),
            ais: HashMap::new(),
            states: HashMap::new(),
            renders: HashMap::new(),
            owner: HashMap::new(),
            alignments: HashMap::new(),
            healths: HashMap::new()
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Components {
    pub coords: VecIndexedByEid<Coordinates>,
    pub blocking: VecIndexedByEid<BlockingType>,
    pub decision_timers: VecIndexedByEid<Timer>,
    pub ais: VecIndexedByEid<Ai>,
    pub states: VecIndexedByEid<u32>,
    pub renders: VecIndexedByEid<Render>,
    pub owner: VecIndexedByEid<usize>,
    pub alignments: VecIndexedByEid<AlignmentType>,
    pub healths: VecIndexedByEid<i32>
}

impl Components {
    pub fn initialize(capacity: usize) -> Components {
        Components {
            coords: VecIndexedByEid::initialize(capacity),
            blocking: VecIndexedByEid::initialize(capacity),
            decision_timers: VecIndexedByEid::initialize(capacity),
            ais: VecIndexedByEid::initialize(capacity),
            states: VecIndexedByEid::initialize(capacity),
            renders: VecIndexedByEid::initialize(capacity),
            owner: VecIndexedByEid::initialize(capacity),
            alignments: VecIndexedByEid::initialize(capacity),
            healths: VecIndexedByEid::initialize(capacity)
        }
    }

    pub fn to_maps(&self) -> ComponentMaps {
        ComponentMaps {
            coords: self.coords.clone().to_map(),
            blocking: self.blocking.clone().to_map(),
            decision_timers: self.decision_timers.clone().to_map(),
            ais: self.ais.clone().to_map(),
            states: self.states.clone().to_map(),
            renders: self.renders.clone().to_map(),
            owner: self.owner.clone().to_map(),
            alignments: self.alignments.clone().to_map(),
            healths: self.healths.clone().to_map()
        }
    } 
}
