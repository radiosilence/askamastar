//! What there is to see in the kitchen at one moment, and what a change to it came to.

#[derive(Clone, PartialEq)]
pub struct Dish {
    pub id: u32,
    pub table: usize,
    pub name: String,
    pub stage: String,
}

#[derive(Clone, PartialEq)]
pub struct Ticket {
    pub id: u32,
    /// Which of the evening's it is, from 0.
    pub nth: usize,
    pub table: usize,
    pub minutes: u64,
    pub dishes: Vec<Dish>,
    pub ready: usize,
}

#[derive(Clone, PartialEq)]
pub struct Station {
    pub name: String,
    pub dishes: Vec<Dish>,
}

#[derive(Clone, Default)]
pub struct Scene {
    pub tickets: Vec<Ticket>,
    pub stations: Vec<Station>,
    /// Those that have gone out.
    pub served: Vec<Ticket>,
}

/// One thing that happens: what there was, what there is, what was asked of the database for it and what the page of the
/// pass was sent.
#[derive(Clone)]
pub struct Moment {
    pub before: Scene,
    pub now: Scene,
    pub asked: Vec<String>,
    pub sent: Vec<String>,
}

/// One press that several windows were sent something for.
#[derive(Clone)]
pub struct Press {
    /// Of the database, for all of them.
    pub asked: Vec<String>,
    pub pass: Vec<String>,
    pub grill: Vec<String>,
}
