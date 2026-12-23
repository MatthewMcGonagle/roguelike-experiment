use sdl3::Error;
use sdl3::pixels::Color;
use serde::{Deserialize, Serialize};

/** Buffer only tracks owner, we can add the new eid to the owner. Correct representation of state
 * should demand that the owner already exists before we try to make this entity.
 */
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EntityBuffer {
    pub ai: Option<Ai>,
    pub alignment: Option<AlignmentType>,
    pub blocking: Option<BlockingType>,
    pub coords: Option<Coordinates>,
    pub decision_timer: Option<Timer>,
    pub health: Option<i32>,
    pub owner: Option<usize>,
    pub render: Option<Render>,
    pub state: Option<u32>
}

impl EntityBuffer {
    pub fn empty() -> EntityBuffer {
        EntityBuffer {
            ai: None,
            alignment: None,
            blocking: None,
            coords: None,
            decision_timer: None,
            health: None,
            owner: None,
            render: None,
            state: None
        }
    }
}

#[derive(Debug)]
pub enum Errors {
    UnknownWorldState(String),
    CoordinateMissing,
    MissingExpectedEid,
    MissingOwner(usize),
    SpaceAlreadyNonempty,
    UnexpectedlyEmpty,
    NotExpectingAiForUser,
    SDL3Error(Error),
    Generic(String)
}

#[derive(Clone, Debug, PartialEq)]
pub enum ComponentType {
    ComponentTypeList,
    Coordinates,
    DecisionTimer,
    Ai,
    State,
    Render,
    Owner,
    Blocking,
    Alignment,
    Health
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialOrd, PartialEq, Serialize)]
pub struct Coordinates {
    pub x: usize,
    pub y: usize 
}

#[derive(Clone, Debug)]
pub enum WorldState {
    Wall(usize, usize)
}

#[derive(Clone, Debug, PartialEq)]
pub enum SpaceData {
    Empty,
    HasEid(usize)
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum BlockingType {
    Movement
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Timer { pub time: u32, pub reset: u32 }

pub enum TimerResult {
    Tick,
    Reset
}

impl Timer {
    pub fn update(&mut self) -> TimerResult {
        self.time = self.time - 1;
        if self.time <= 0 {
            self.time = self.reset;
            return TimerResult::Reset;
        }
        return TimerResult::Tick;
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum Ai {
    AlternateDirections(usize, Direction, Direction),
    AddAvailableSquare,
    KillOwner,
    User,
    Hunter
}

#[derive(Clone, Deserialize, Debug, PartialEq, Serialize)]
pub struct ColorBuffer {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8
}

impl ColorBuffer {
    pub fn from_rgb(r: u8, g: u8, b: u8) -> ColorBuffer {
        ColorBuffer { r: r, g: g, b: b, a: 255 }
    }

    pub fn to_color(&self) -> Color {
        Color { r: self.r, g: self.g, b: self.b, a: self.a }
    }
}

#[derive(Clone, Deserialize, Debug, PartialEq, Serialize)]
pub struct Render {
    pub color: ColorBuffer
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum AlignmentType {
    User,
    Neutral,
    HostileToUser
}

pub struct Display {
    pub width: u32,
    pub height: u32,
    pub coord_scale: usize
}

impl Display {
    pub fn empty() -> Display {
        Display { width: 0, height: 0, coord_scale: 0}
    }
}

#[derive(PartialEq)]
pub enum LoopState {
    RunTimers,
    MakeDecisions,
    DoActions,
    User(usize)
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum Sign {
    Positive,
    Zero,
    Negative
}

impl Sign {
    pub fn as_i32(x: &Sign) -> i32 {
        match x {
            Sign::Positive => 1,
            Sign::Zero => 0,
            Sign::Negative => -1
        }
    }

    pub fn from_i32(x: i32) -> Sign {
        if x < 0 { Sign::Negative }
        else if x > 0 { Sign::Positive }
        else { Sign::Zero }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Direction {
    pub x: Sign,
    pub y: Sign
}

pub enum Action {
    Move(usize, Direction),
    Attack(usize, usize),
    Spawn(usize),
    Kill(usize),
    Wait
}

pub enum Reaction {
    Kill(usize)
}

pub struct DecisionReady {
    pub e_id: usize
}

pub struct ToKill {
    pub e_id: usize
}
