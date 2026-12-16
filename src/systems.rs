use sdl3::keyboard::Keycode;
use sdl3::rect::Rect;
use sdl3::render::Canvas;
use sdl3::video::Window;

use crate::components::*;
use crate::components::for_entities::*;
use crate::containers::*;
use crate::data::*;
use crate::game_state::*;
use crate::entities::Entities;
use crate::queries::*;

use std::cmp;
use std::collections::BinaryHeap;
use std::collections::HashMap;

fn draw_square(coords: &Coordinates, coord_scale: usize, render: &Render, canvas: &mut Canvas<Window>) -> Result<(), Errors> {
    let square = Rect::new((coords.x * coord_scale) as i32, (coords.y * coord_scale) as i32, coord_scale as u32, coord_scale as u32);
    canvas.set_draw_color(render.color.to_color());
    canvas.fill_rect(square).map_err(|e| Errors::SDL3Error(e))
}

pub fn draw_squares(
    coords: &VecIndexedByEid<Coordinates>, coord_scale: usize, renders: &VecIndexedByEid<Render>, canvas: &mut Canvas<Window>) -> Result<(), Errors> { 
    for (e_id, c) in coords.iter_w_eid() {
        match c {
            None => (),
            Some(c) => {
                match renders.get(e_id) {
                    None => (),
                    Some(render) => draw_square(c, coord_scale, render, canvas)?
                }
            }
        }
    }
    Ok(())
}

fn update_timer(timer: &mut Timer) -> bool {
    match timer.update() {
        TimerResult::Tick => false,
        TimerResult::Reset => true
    }
}

pub fn update_timers(decision_timers: &mut VecIndexedByEid<Timer>, decisions_ready: &mut DecisionsReady) {
    for (e_id, maybe_timer) in decision_timers.iter_mut_w_eid() {
        if let Some(t) = maybe_timer.as_mut() { 
            if update_timer(t) {
                decisions_ready.add(e_id);
            }
        }
    }
}

fn move_coords_for_blocking(e_id: usize, e_coords: &mut VecIndexedByEid<Coordinates>, c_query: &mut CoordinatesQuery, target_coords: Coordinates) -> Option<()> {
    let target_space = c_query.get_mut(target_coords.x, target_coords.y).ok()?;
    match target_space {
        SpaceData::Empty => {
            let e_coords = e_coords.get_mut(e_id)?;
            *target_space = SpaceData::HasEid(e_id);
            let origin = c_query.get_mut(e_coords.x, e_coords.y).ok()?;
            *e_coords = target_coords;
            *origin = SpaceData::Empty;
            Some(())
        }
        SpaceData::HasEid(other_e_id) => { println!("{e_id} BLOCKED by {other_e_id}"); None }
    }
}

fn move_coords(
    e_id: usize, blocking: &mut VecIndexedByEid<BlockingType>, e_coords: &mut VecIndexedByEid<Coordinates>, c_query: &mut CoordinatesQuery, target_coords: Coordinates
    ) -> Option<()> {
    if blocking.get(e_id).map(|b| b.clone() == BlockingType::Movement).unwrap_or(false) {
        move_coords_for_blocking(e_id, e_coords, c_query, target_coords)
    } else {
        let coords = e_coords.get_mut(e_id)?;
        *coords = target_coords;
        Some(())
    }
}

fn target_of_shift(coords: &Coordinates, coord_width: usize, coord_height: usize, shift: (i32, i32)) -> Coordinates {
    let (shift_x, shift_y) = shift;
    let target_x_no_mod: i32 = (coords.x as i32) + shift_x;
    let target_y_no_mod: i32 = (coords.y as i32) + shift_y;
    let target_x = if target_x_no_mod < 0 { target_x_no_mod + (coord_width as i32) } else { target_x_no_mod };
    let target_y = if target_y_no_mod < 0 { target_y_no_mod + (coord_height as i32) } else { target_y_no_mod };
    Coordinates { x: (target_x as usize) % coord_width, y: (target_y as usize) % coord_height }
}

fn shift(
    e_id: usize,
    blocking: &mut VecIndexedByEid<BlockingType>,
    e_coords: &mut VecIndexedByEid<Coordinates>,
    c_query: &mut CoordinatesQuery,
    coord_width: usize,
    coord_height: usize,
    shift: (i32, i32)
    ) -> Option<()> {
    let coords = e_coords.get(e_id)?;
    let target_coords = target_of_shift(coords, coord_width, coord_height, shift);
    move_coords(e_id, blocking, e_coords, c_query, target_coords)
}

fn spawn_square_in_empty_space(
    e_id: usize, components: &mut Components, queries: &mut Queries, entities: &mut Entities, coords: Coordinates) -> Result<(), Errors> {
    let square_ai = match components.states.get(e_id).unwrap() {
        0 => Ai::AlternateDirections(0, Direction {x: Sign::Negative, y: Sign::Zero}, Direction {x: Sign::Positive, y: Sign::Zero}),
        _ => Ai::AlternateDirections(0, Direction {x: Sign::Zero, y: Sign::Negative }, Direction {x: Sign::Zero, y: Sign::Positive})
    };
    components.states.get_mut(e_id).map(|s| *s = (*s + 1u32) % 2);
    let spawned_e_id = entities.add_timed_square(
        components,
        queries,
        coords,
        10,
        square_ai,
        AlignmentType::User,
        1,
        Render { color: ColorBuffer::from_rgb(255, 255, 255) }
    )?;
    entities.add_kill_timer(components, queries, 140, spawned_e_id)
}

fn spawn_square(e_id: usize, components: &mut Components, queries: &mut Queries, entities: &mut Entities) -> Result<(), Errors> {
    let coords = components.coords.get(e_id).ok_or(Errors::CoordinateMissing)?;
    match queries.coords_query.get(coords.x, coords.y)? {
        SpaceData::Empty => spawn_square_in_empty_space(e_id, components, queries, entities, coords.clone()),
        SpaceData::HasEid(_) => Ok(())
    }
}

fn decide_alternate_directions(
    e_id: usize, state: &mut usize, dir0: &Direction, dir1: &Direction, components: &Components, queries: &Queries) -> Result<Action, Errors> {
    let coords = components.coords.get(e_id).ok_or(Errors::MissingExpectedEid)?;
    let mut decided = false;
    let mut tries = 0;
    let mut action = Action::Wait;
    let coord_width = queries.coords_query.coord_width;
    let coord_height = queries.coords_query.coord_height;

    while !decided && tries < 2 {
        tries += 1;
        let direction = match state {
            0 => dir0,
            _ => dir1
        };
        let (shift_x, shift_y) = shift_of(&direction);
        let target_coords = target_of_shift(coords, coord_width, coord_height, (shift_x, shift_y));
        let space = queries.coords_query.get(target_coords.x, target_coords.y)?;
        action = match space {
            SpaceData::Empty => {
                decided = true;
                Action::Move(e_id, direction.clone())
            },
            SpaceData::HasEid(target_id) => {
                match (components.alignments.get(e_id), components.alignments.get(*target_id)) {
                    (Some(AlignmentType::HostileToUser), Some(AlignmentType::User)) => {
                        decided = true;
                        Action::Attack(e_id, *target_id)
                    },
                    (Some(AlignmentType::User), Some(AlignmentType::HostileToUser)) => {
                        decided = true;
                        Action::Attack(e_id, *target_id)
                    },
                    _ => {
                        *state = (*state + 1) % 2;
                        Action::Wait
                    }
                }
            }
        };
    }
    Ok(action)
}

fn distance_squared(c: &Coordinates, d: &Coordinates) -> i32 {
    i32::pow((c.x as i32) - (d.x as i32), 2) +
        i32::pow((c.y as i32)- (d.y as i32), 2)
}

fn find_neighbors(c: &Coordinates) -> Vec<Coordinates> {
    let mut nbrs = Vec::from([]);
    for i in -1i32..2 {
        for j in -1i32..2 {
            if i != 0 || j != 0 {
                let new_x = (c.x as i32) + i;
                let new_y = (c.y as i32) + j;
                if new_x >= 0 && new_y >= 0 {
                    nbrs.push(Coordinates{x: new_x as usize, y: new_y as usize})
                }
            }
        }
    };
    nbrs
}

#[derive(Eq, Ord, PartialOrd, PartialEq)]
struct PathBuffer {
    negative_a_star_length: i32,
    negative_path_length: i32,
    neg_dest_nbrs_l_infinity_path: i32,
    neg_dest_nbrs_l1_path: i32,
    maybe_edge_begin: Option<Coordinates>,
    edge_end: Coordinates
}

fn find_path_next_move(path_length_max: i32, origin: &Coordinates, dest: &Coordinates, queries: &Queries) -> Result<Option<Coordinates>, Errors> {
    // We distinguish between a path **distance** and a path length, i.e. the path distance is the
    // minimum of path all lengths.
    let mut known_path_prev: HashMap<Coordinates, Option<Coordinates>> = HashMap::new();
    let mut path_lengths_nbrs_of_known: BinaryHeap<PathBuffer> = BinaryHeap::new();
    
    // To prevent zig-zagging, we break ties in l-infinity path length using the total l-infinity
    // line distance to the neighbors of the destination over the path history. This also puts a hunter in position to
    // anticipate dodging by its target. Note that we are only breaking ties in the l-infinity path
    // length, so the final tie break that really matters is the one before the destination. So to
    // prevent zig-zagging in an earlier part of the path, we need a tie breaker the "remembers" the
    // entire path so far. So we use a total along the path.
    //
    // For ties in this destination l-infinity destination nbrs distance total, we then use the l-1 total distance of nbrs.
    // Consider the following situation:
    //      _   o   _               o   _   _
    //      _   _   _               _   _   _
    //      _   _   _               _   _   _
    //      _   d   _       vs      _   d   _
    //      _   _   _               _   _   _
    //
    // Left total l-infinity nbr distance is 3 * 2 + 2 * 3 + 3 * 4
    // Right total l-infinity nbr distance is 3 * 2 + 2 * 3 + 3 * 4
    // However, the l-1's are
    // Left = 1 * 2 + 2 * 3 + 3 * 4 + 2 * 5 = 30
    // Right = 1 * 2 + 2 * 3 + 2 * 4 + 2 * 5 + 1 * 6 = 34
    // So we can break the tie into the preferred situation (i.e. the centered left) using the
    // l1-total. Again, we need to use something that "remembers" the path, so we use the total
    // along the path so far.
    let dest_nbrs = find_neighbors(&dest);
    let origin_l_infinity_dest =
        cmp::max(
            ((origin.x as i32) - (dest.x as i32)).abs(),
            ((origin.y as i32) - (dest.y as i32)).abs());

    let origin_l_infinity_dest_nbrs = dest_nbrs
        .iter()
        .map(|dn|
            cmp::max(
                ((origin.x as i32) - (dn.x as i32)).abs(),
                ((origin.y as i32) - (dn.y as i32)).abs()))
        .reduce(|a, b| a + b)
        .unwrap_or(0);
    let origin_l1_dest_nbrs = dest_nbrs
        .iter()
        .map(|dn|
            ((origin.x as i32) - (dn.x as i32)).abs() +
            ((origin.y as i32) - (dn.y as i32)).abs())
        .reduce(|a, b| a + b)
        .unwrap_or(0);

    path_lengths_nbrs_of_known.push(
        PathBuffer {
            negative_a_star_length: -origin_l_infinity_dest,
            negative_path_length: 0,
            neg_dest_nbrs_l_infinity_path: -origin_l_infinity_dest_nbrs,
            neg_dest_nbrs_l1_path: -origin_l1_dest_nbrs,
            maybe_edge_begin: None,
            edge_end: origin.clone()
        });

    while let Some(minimal_path) = path_lengths_nbrs_of_known.pop() && !known_path_prev.contains_key(&dest) {
        if -minimal_path.negative_path_length < path_length_max && !known_path_prev.contains_key(&minimal_path.edge_end) {
            known_path_prev.insert(minimal_path.edge_end.clone(), minimal_path.maybe_edge_begin.clone());
            for nbr in find_neighbors(&minimal_path.edge_end) {
                let nbr_is_dest = nbr == *dest;
                let nbr_is_empty = queries.coords_query.get(nbr.x, nbr.y).map(|s| *s == SpaceData::Empty).unwrap_or(false);
                if !known_path_prev.contains_key(&nbr) && (nbr_is_dest || nbr_is_empty) {
                    let l_infinity_dest = cmp::max(
                        ((nbr.x as i32) - (dest.x as i32)).abs(),
                        ((nbr.y as i32) - (dest.y as i32)).abs());
                    let l_infinity_dest_nbrs = dest_nbrs
                        .iter()
                        .map(|dn| 
                            cmp::max(
                                ((nbr.x as i32) - (dn.x as i32)).abs(),
                                ((nbr.y as i32) - (dn.y as i32)).abs()))
                        .reduce(|a, b| a + b)
                        .unwrap_or(0);
                    let l1_dest_nbrs = dest_nbrs
                        .iter()
                        .map(|dn|
                            ((nbr.x as i32) - (dn.x as i32)).abs() +
                            ((nbr.y as i32) - (dn.y as i32)).abs())
                        .reduce(|a, b| a + b)
                        .unwrap_or(0);
                    path_lengths_nbrs_of_known.push(
                        PathBuffer {
                            negative_a_star_length: minimal_path.negative_path_length - 1 - l_infinity_dest,
                            negative_path_length: minimal_path.negative_path_length-1,
                            neg_dest_nbrs_l_infinity_path: minimal_path.neg_dest_nbrs_l_infinity_path-l_infinity_dest_nbrs,
                            neg_dest_nbrs_l1_path: minimal_path.neg_dest_nbrs_l1_path-l1_dest_nbrs,
                            maybe_edge_begin: Some(minimal_path.edge_end.clone()),
                            edge_end: nbr.clone()
                        });
                }
            }
        }
    };

    let mut prev = Some(dest);
    let mut maybe_next_move: Option<Coordinates> = None;
    while let Some(p) = prev && let Some(maybe_edge_origin) = known_path_prev.get(&p) {
        if let Some(edge_origin) = maybe_edge_origin && origin == edge_origin {
            maybe_next_move = Some(p.clone());
        }
        prev = maybe_edge_origin.as_ref();
    }
    Ok(maybe_next_move)
}

fn decide_hunting_target<'a>(
    max_path_length: i32,
    e_id: usize,
    hunter_coords: &Coordinates,
    target_alignment: &AlignmentType,
    target_coords: &Coordinates,
    alignments: &VecIndexedByEid<AlignmentType>,
    queries: &Queries)
    -> Result<Action, Errors> {

    let next_move = find_path_next_move(max_path_length, hunter_coords, target_coords, queries)?;
    let space_data = next_move.clone().map(|c| queries.coords_query.get(c.x, c.y)).transpose()?;

    let space_alignment = match space_data {
        Some(SpaceData::HasEid(se)) => alignments.get(*se),
        _ => None
    };

    let direction = next_move.map(|c| Direction {
        x: Sign::from_i32((c.x as i32) - (hunter_coords.x as i32)),
        y: Sign::from_i32((c.y as i32) - (hunter_coords.y as i32))
    });


    let action = match direction {
        None => Action::Wait,
        Some(d) => match space_data {
            Some(SpaceData::Empty) => Action::Move(e_id, d),
            Some(SpaceData::HasEid(se)) => match space_alignment {
                None => Action::Wait,
                Some(a) if *a == *target_alignment => Action::Attack(e_id, *se),
                Some(_) => Action::Wait
            },
            None => Action::Wait
        }
    };
    Ok(action)
}

fn find_hunting_target<'a>(
    max_line_distance: i32, hunter_coords: &Coordinates, alignment: &AlignmentType, coordinates: &'a VecIndexedByEid<Coordinates>, queries: &Queries)
    -> Result<Option<(AlignmentType, i32, usize, &'a Coordinates)>, Errors>
{
    let target_alignment = match alignment {
        AlignmentType::User => Ok(AlignmentType::HostileToUser),
        AlignmentType::HostileToUser => Ok(AlignmentType::User),
        AlignmentType::Neutral => Err(Errors::Generic(String::from("Hunter should have user or hostile to user alignment")))
    }?;
    let target_alignment_ids = queries.alignments.get(&target_alignment)
        .into_iter()
        .flatten();
    let targets = target_alignment_ids 
        .flat_map(|x| coordinates.get(*x).map(|c| (*x, c)))
        .map(|(x, c)| (distance_squared(hunter_coords, c), x, c))
        .filter(|(d2, _, _)| *d2 <= i32::pow(max_line_distance, 2));

    Ok(targets.min().map(|(d2, x, c)| (target_alignment, d2, x, c)))
}

fn decide_hunting<'a>(
    e_id: usize,
    coords: &Coordinates,
    alignment: &AlignmentType,
    coordinates: &'a VecIndexedByEid<Coordinates>,
    alignments: &VecIndexedByEid<AlignmentType>,
    queries: &Queries) ->
    Result<Action, Errors>
{
    let max_distance = 5;
    let target = find_hunting_target(max_distance, coords, alignment, coordinates, queries)?;

    match target {
        None => Ok(Action::Wait),
        Some((target_alignment, _, _, target_coords)) =>
            decide_hunting_target(max_distance, e_id, coords, &target_alignment, target_coords, alignments, queries)
    }
}

fn make_decision(e_id: usize, ai: &mut Ai, components: &Components, queries: &Queries) -> Result<Action, Errors> {
    match ai {
        Ai::AlternateDirections(s,dir0, dir1) => decide_alternate_directions(e_id, s, dir0, dir1, components, queries),
        Ai::AddAvailableSquare => Ok(Action::Spawn(e_id)),
        Ai::KillOwner => components.owner.get(e_id).map(|&o| Action::Kill(o)).ok_or_else(|| Errors::MissingOwner(e_id)),
        Ai::User => Err(Errors::NotExpectingAiForUser),
        Ai::Hunter => decide_hunting(
            e_id,
            components.coords.get(e_id).ok_or(Errors::Generic(String::from("Hunter should have coords")))?,
            components.alignments.get(e_id).ok_or(Errors::Generic(String::from("Hunter should have alignment")))?,
            &components.coords,
            &components.alignments,
            queries)
    }
}

fn shift_of(direction: &Direction) -> (i32, i32) {
    (Sign::as_i32(&direction.x), Sign::as_i32(&direction.y))
}

pub fn make_decisions( 
    decisions_ready: &mut DecisionsReady, components: &mut Components, queries: &Queries, planned_actions: &mut PlannedActions
    ) -> Result<Option<LoopState>, Errors> {
    let mut e_id_needs_user_decision: Option<usize> = None;

    while !decisions_ready.values.is_empty() && e_id_needs_user_decision.is_none() {
        let e_id = decisions_ready.values.pop().unwrap();
        let mut ai = (components.ais.get_mut(e_id).ok_or(Errors::MissingExpectedEid)?).clone();
        match ai {
            Ai::User => {
                e_id_needs_user_decision = Some(e_id);
            },
            _ => {
                let action = make_decision(e_id, &mut ai, components, queries)?;
                let entity_ai = components.ais.get_mut(e_id).ok_or(Errors::MissingExpectedEid)?;
                planned_actions.values.push(action);
                *entity_ai = ai;
            }
        }
    }

    if e_id_needs_user_decision.is_some() {
        Ok(Some(LoopState::User(e_id_needs_user_decision.unwrap())))
    } else {
        Ok(None)
    }
}

fn decide_user_direction_action(e_id: usize, direction: Direction, components: &Components, queries: &Queries) -> Result<Action, Errors> {
    let shift = shift_of(&direction);
    let user_coords = components.coords.get(e_id).ok_or(Errors::MissingExpectedEid)?;
    let target_coords = target_of_shift(user_coords, queries.coords_query.coord_width, queries.coords_query.coord_height, shift);
    match queries.coords_query.get(target_coords.x, target_coords.y)? {
        SpaceData::Empty => Ok(Action::Move(e_id, direction)),
        SpaceData::HasEid(target_eid) => match components.alignments.get(*target_eid) {
            Some(AlignmentType::HostileToUser) => Ok(Action::Attack(e_id, *target_eid)),
            _ => Ok(Action::Wait)
        }
    }
}

pub fn make_user_decision(e_id: usize, key_press: &Keycode, planned_actions: &mut PlannedActions, components: &Components, queries: &Queries) ->
    Result<Option<LoopState>, Errors> {
    let loop_state = match key_press {
        Keycode::J => {
            let action = decide_user_direction_action(e_id, Direction {x: Sign::Zero, y: Sign::Positive}, components, queries)?;
            planned_actions.values.push(action);
            println!("Pressed J");
            Some(LoopState::MakeDecisions)
        },
        Keycode::K => {
            let action = decide_user_direction_action(e_id, Direction {x: Sign::Zero, y: Sign::Negative}, components, queries)?;
            planned_actions.values.push(action);
            println!("Pressed K");
            Some(LoopState::MakeDecisions)
        },
        Keycode::L => {
            let action = decide_user_direction_action(e_id, Direction {x: Sign::Positive, y: Sign::Zero}, components, queries)?;
            planned_actions.values.push(action);
            println!("Pressed L");
            Some(LoopState::MakeDecisions)
        },
        Keycode::H => {
            let action = decide_user_direction_action(e_id, Direction {x: Sign::Negative, y: Sign::Zero}, components, queries)?;
            planned_actions.values.push(action);
            println!("Pressed H");
            Some(LoopState::MakeDecisions)
        },
        Keycode::Period => {
            println!("Wait");
            Some(LoopState::MakeDecisions)
        },
        _ => None
    };
    Ok(loop_state)
}

fn do_attack(e_id: usize, target_id: usize, components: &mut Components) -> Option<Reaction> {
    println!("{e_id} attacks {target_id}");
    let maybe_h = components.healths.get_mut(target_id);
    match maybe_h {
        Some(h) => {
            *h -= 1;
            println!("    health now {h}");
            if *h <= 0 { Some(Reaction::Kill(target_id)) }
            else { None }
        },
        None => {
            println!("    but has no health");
            None
        }
    }
}

fn do_action(
    action: Action, to_kill: &mut ToKill, components: &mut Components, queries: &mut Queries, entities: &mut Entities)
        -> Result<Option<Reaction>, Errors> {
    match action {
        Action::Move(e_id, direction) => {
            let w = queries.coords_query.coord_width.clone();
            let h = queries.coords_query.coord_height.clone();
            shift(e_id, &mut components.blocking, &mut components.coords, &mut queries.coords_query, w, h, shift_of(&direction));
            Ok(None)
        },
        Action::Spawn(e_id) => { spawn_square(e_id, components, queries, entities).map(|_x| None) },
        Action::Kill(e_id) => { to_kill.values.push(e_id); Ok(None) },
        Action::Attack(e_id, target_id) => Ok(do_attack(e_id, target_id, components)),
        _ => Ok(None)
    }
}

pub fn do_actions(game_state: &mut GameState) -> Result<(), Errors> {
    while !game_state.planned_actions.values.is_empty() {
        let action = game_state.planned_actions.values.pop().unwrap();
        match do_action(action, &mut game_state.to_kill, &mut game_state.components, &mut game_state.queries, &mut game_state.entities)? {
            Some(reaction) => game_state.reactions_ready.values.push(reaction),
            None => ()
        }
    }
    Ok(())
}

fn do_reaction(reaction: Reaction, to_kill: &mut ToKill) {
    match reaction {
        Reaction::Kill(e_id) => to_kill.values.push(e_id)
    }
}

pub fn do_reactions(reactions_ready: &mut ReactionsReady, to_kill: &mut ToKill) {
    while !reactions_ready.values.is_empty() {
        let reaction = reactions_ready.values.pop().unwrap();
        do_reaction(reaction, to_kill);
    }
}

pub fn do_killings(to_kill: &mut ToKill, components: &mut Components, queries: &mut Queries, entities: &mut Entities) {
    while !to_kill.values.is_empty() {
        let e_id = to_kill.values.pop().unwrap();
        entities.remove(e_id, components, queries);
    }
}

pub fn add_world_states(entities: &mut Entities, components: &mut Components, queries: &mut Queries, world_states: Vec<WorldState>)
    -> Result<(), Errors> {
    let wall_color = ColorBuffer::from_rgb(150, 150, 150);

    for state in world_states {
        match state {
            WorldState::Wall(x, y) => { entities.add_wall_block(components, queries, Coordinates {x: x, y: y}, Render {color: wall_color.clone()})?; }
        }
    }

    Ok(())
}
