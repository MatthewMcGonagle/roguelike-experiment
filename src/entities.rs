mod free_eids;

use crate::components::*;
use crate::containers::ByEid;
use crate::data::*;
use crate::queries::*;
use crate::state_storage::*;
use free_eids::FreeEids;
use std::collections::HashMap;

pub struct Entities {
    free_ids: FreeEids,
    pub active_ids: Vec<usize>
}

impl Entities {
    pub fn initialize(free_ids_allocation_size: usize) -> Entities {
        Entities {
            free_ids: FreeEids::initialize(free_ids_allocation_size),
            active_ids: Vec::with_capacity(free_ids_allocation_size)
        }
    }

    fn ensure_coords_free_when_needed(queries: &Queries, entity: &EntityBuffer) -> Result<(), Errors> {
        match entity.blocking {
            Some(BlockingType::Movement) => match entity.coords.as_ref() {
                Some(c) => {
                    let space_data = queries.coords_query.get(c.x, c.y)?;
                    if let SpaceData::Empty = space_data {
                        Ok(())
                    } else { Err(Errors::SpaceAlreadyNonempty) }
                },
                None => Ok(())
            },
            None => Ok(())
        }
    }

    pub fn ensure_owner_exists(queries: &mut Queries, entity: &EntityBuffer) -> Result<(), Errors> {
        match entity.owner {
            Some(x) => {
                if queries.component_types.get(x).is_some() {
                    Ok(())
                } else { Err(Errors::MissingExpectedEid) }
            },
            None => Ok(())
        }
    }

    pub fn add_to_coords_query_when_needed(queries: &mut Queries, entity: &EntityBuffer, e_id: usize) -> Result<(), Errors> {
        let _ = match entity.blocking {
            Some(BlockingType::Movement) => entity.coords.as_ref()
                .map(|c|
                    queries.coords_query.add(c.x, c.y, SpaceData::HasEid(e_id)))
                .transpose()?,
            None => None
        };
        Ok(())
    }

    pub fn add_to_owns_query(queries: &mut Queries, owner_id: usize, e_id: usize) -> () {
        queries.owns.create_or_push(owner_id, e_id);
    }

    pub fn add_entity_buffer(&mut self, components: &mut Components, queries: &mut Queries, entity: &EntityBuffer) -> Result<usize, Errors> {
        Entities::ensure_coords_free_when_needed(queries, entity)?;
        Entities::ensure_owner_exists(queries, entity)?;

        let e_id = self.free_ids.pop()?;
        self.active_ids.push(e_id);

        entity.owner.map(|o| Entities::add_to_owns_query(queries, o, e_id));
        Entities::add_to_coords_query_when_needed(queries, entity, e_id)?;

        let components_added = Vec::from([
            entity.ai.as_ref().map(|ai| { components.ais.add_or_replace(e_id, ai.clone()); ComponentType::Ai }),
            entity.alignment.as_ref().map(|a| {
                // TODO: Make an error when missing.
                let _ = queries.alignments.get_mut(a).map(|es| es.insert(e_id));
                components.alignments.add_or_replace(e_id, a.clone());
                ComponentType::Alignment
                }),
            entity.blocking.as_ref().map(|b| { components.blocking.add_or_replace(e_id, b.clone()); ComponentType::Blocking }),
            entity.coords.as_ref().map(|cs| { components.coords.add_or_replace(e_id, cs.clone()); ComponentType::Coordinates }),
            entity.decision_timer.as_ref().map(|dt| { components.decision_timers.add_or_replace(e_id, dt.clone()); ComponentType::DecisionTimer }),
            entity.health.as_ref().map(|h| { components.healths.add_or_replace(e_id, h.clone()); ComponentType::Health }),
            entity.owner.map(|o| { components.owner.add_or_replace(e_id, o); ComponentType::Owner }),
            entity.render.as_ref().map(|r| { components.renders.add_or_replace(e_id, r.clone()); ComponentType::Render }),
            entity.state.as_ref().map(|s| { components.states.add_or_replace(e_id, s.clone()); ComponentType::State })
        ]).into_iter().flatten().collect();
        queries.component_types.add_or_replace(e_id, components_added);

        Ok(e_id)
    }

    pub fn add_state_storage(&mut self, components: &mut Components, queries: &mut Queries, state_store: &StateStorage) -> Result<(), Errors> {
        let mut sid_to_eid: HashMap<usize, usize> = HashMap::new();
        let mut updated_owner;

        for entity in &state_store.entities {
            // first change the owner id to correct eid when necessary.
            let with_updated_owner=
                if let Some(owner_sid) = entity.entity.owner {
                    let owner_eid = sid_to_eid.get(&owner_sid).ok_or(Errors::MissingExpectedEid)?;
                    updated_owner = entity.entity.clone();
                    updated_owner.owner = Some(*owner_eid);
                    &updated_owner
                } else {
                    &entity.entity
                };
            let e_id = self.add_entity_buffer(components, queries, with_updated_owner)?;
            sid_to_eid.insert(entity.sid, e_id);
        }

        Ok(())
    }

    pub fn add_wall_block(&mut self, components: &mut Components, queries: &mut Queries, coords: Coordinates, render: Render) -> Result<usize, Errors> {
        let entity_data = EntityBuffer {
            ai: None,
            alignment: None,
            blocking: Some(BlockingType::Movement),
            coords: Some(coords),
            decision_timer: None,
            health: None,
            owner: None,
            render: Some(render),
            state: None
        };

        self.add_entity_buffer(components, queries, &entity_data)
    }

    pub fn add_timed_square(
        &mut self,
        components: &mut Components,
        queries: &mut Queries,
        coords: Coordinates,
        time_size: u32,
        ai: Ai,
        alignment: AlignmentType,
        health: i32,
        render: Render
    ) -> Result<usize, Errors> {
        let entity_data = EntityBuffer {
            ai: Some(ai),
            alignment: Some(alignment),
            blocking: Some(BlockingType::Movement),
            coords: Some(coords),
            decision_timer: Some(Timer { time: time_size, reset: time_size }),
            health: Some(health),
            owner: None,
            render: Some(render),
            state: None
        };

        self.add_entity_buffer(components, queries, &entity_data)
    } 

    pub fn add_timed_square_creator(
        &mut self, components: &mut Components, queries: &mut Queries, coords: Coordinates, time_size: u32) -> Result<(), Errors> {
        let entity_data = EntityBuffer {
            ai: Some(Ai::AddAvailableSquare),
            alignment: None,
            blocking: None,
            coords: Some(coords),
            decision_timer: Some(Timer { time: time_size, reset: time_size }),
            health: None,
            owner: None,
            render: None,
            state: Some(0)
        };

        let _ = self.add_entity_buffer(components, queries, &entity_data)?;
        Ok(())
    }

    pub fn add_kill_timer(&mut self, components: &mut Components, queries: &mut Queries, time_size: u32, target_e_id: usize) -> Result<(), Errors> {
        let entity_data = EntityBuffer {
            ai: Some(Ai::KillOwner),
            alignment: None,
            blocking: None,
            coords: None,
            decision_timer: Some(Timer { time: time_size, reset: time_size }),
            health: None,
            owner: Some(target_e_id),
            render: None,
            state: None
        };

        let _ = self.add_entity_buffer(components, queries, &entity_data)?;
        Ok(())
    }

    pub fn remove(&mut self, e_id: usize, components: &mut Components, queries: &mut Queries) {
        // Should only be one element.
        let inds: Vec<usize> =
            self.active_ids.iter().enumerate()
                .map(|(i, id)| (i, *id))
                .filter(|(_, id)| *id == e_id)
                .map(|(i, _)| i)
                .collect();

        // Make sure we only make the e_id free if we actually deactivated it.
        if let Some(i) = inds.get(0) {
            self.active_ids.swap_remove(*i);
            self.free_ids.push(e_id);
        }

        // To avoid borrow checker difficulties, let us just collect a list. This will also help us
        // avoid any dropped linkage errors created by deletion process. 
        let owns: Vec<usize> = queries.owns.get(e_id).into_iter().flat_map(|x| x.clone()).collect();
        for x in owns {
            self.remove(x, components, queries);
        }

        if let Some(&owner) = components.owner.get(e_id) {
            queries.owns.remove_item_or_destroy(owner, e_id);
        }

        queries.component_types.get(e_id).map(
            |c_types| for c_type in c_types { 
                match c_type {
                    ComponentType::ComponentTypeList => (),
                    ComponentType::Coordinates => {
                        components.coords.get(e_id).map(|c|
                            queries.coords_query.get_mut(c.x, c.y).map(|s| *s = SpaceData::Empty)
                        );
                        components.coords.remove(e_id);
                    },
                    ComponentType::Blocking => components.blocking.remove(e_id),
                    ComponentType::DecisionTimer => components.decision_timers.remove(e_id),
                    ComponentType::Ai => components.ais.remove(e_id),
                    ComponentType::State => components.states.remove(e_id),
                    ComponentType::Render => components.renders.remove(e_id),
                    ComponentType::Owner => components.owner.remove(e_id),
                    ComponentType::Alignment => {
                        components.alignments.get(e_id).clone().map(|a|
                            queries.alignments.get_mut(a).as_mut().map(|es| es.remove(&e_id)));
                        components.alignments.remove(e_id)
                    },
                    ComponentType::Health => components.healths.remove(e_id)
                }
            }
        );

        queries.component_types.remove(e_id);
    }
}
