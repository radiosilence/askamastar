//! Where the list is kept. The database is pretend: it takes its time over each query, prints it and remembers it.

use std::fmt::Display;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use askamastar::Topics;
use tokio::time::sleep;

use super::list::{Count, Person, Price, Section, Step, Task};
use super::log::Log;

/// How long the database takes over a query.
pub const QUERY: Duration = Duration::from_millis(20);

#[derive(Clone, Default)]
pub struct Db {
    data: Arc<Mutex<Data>>,
    pub topics: Topics<Topic>,
    pub log: Log,
}

/// What can change.
#[derive(Hash)]
pub enum Topic {
    /// Which tasks there are.
    List,
    /// Which of them are done, and out of how many.
    Done,
    /// Who does which.
    Whose,
    /// What a task says, and which steps it has.
    Task(u32),
    Step(u32),
    Price,
}

#[derive(Default)]
struct Data {
    tasks: Vec<Task>,
    price: Price,
    last_task: u32,
    last_step: u32,
}

/// What is read. Each of these is a query.
impl Db {
    /// The tasks with their steps: all of them, or what is `left`, or what somebody does.
    pub async fn list(&self, left: bool, whose: Option<Person>) -> Vec<Task> {
        let is_in = |task: &&Task| !(left && task.done) && (whose.is_none() || task.who == whose);
        let list = |data: &Data| data.tasks.iter().filter(is_in).cloned().collect();
        self.ask("the list", list).await
    }

    /// A task with its steps, unless it has gone.
    pub async fn task(&self, id: u32) -> Option<Task> {
        let task = |data: &Data| data.tasks.iter().find(|task| task.id == id).cloned();
        self.ask(format!("task {id}"), task).await
    }

    pub async fn step(&self, id: u32) -> Option<Step> {
        let step = |data: &Data| {
            let mut steps = data.tasks.iter().flat_map(|task| &task.steps);
            steps.find(|step| step.id == id).cloned()
        };
        self.ask(format!("step {id}"), step).await
    }

    pub async fn count(&self) -> Count {
        self.ask("how many are done", |data| Count::of(&data.tasks))
            .await
    }

    pub async fn price(&self) -> Price {
        self.ask("the price", |data| data.price).await
    }

    async fn ask<T>(&self, query: impl Display, read: impl FnOnce(&Data) -> T) -> T {
        println!("{query}");
        sleep(QUERY).await;
        let answer = read(&self.data());
        self.log.add(query.to_string());
        answer
    }

    fn data(&self) -> MutexGuard<'_, Data> {
        self.data.lock().expect("nobody panicked holding it")
    }
}

/// What is done. Each says what it changed, once that is there to be read.
impl Db {
    /// Ticks a task, or takes the tick away. Two people may press the same box, so it is said which.
    pub fn tick(&self, id: u32, done: bool) {
        self.change(id, |task| task.done = done);
        self.topics.changed([Topic::Task(id), Topic::Done]);
    }

    pub fn tick_step(&self, id: u32, done: bool) {
        for task in &mut self.data().tasks {
            let mut steps = task.steps.iter_mut();
            if let Some(step) = steps.find(|step| step.id == id) {
                step.done = done;
            }
        }
        self.topics.changed([Topic::Step(id)]);
    }

    /// Puts a task at the end of its section.
    pub fn add(&self, section: Section, title: &str, who: Option<Person>) -> u32 {
        let id = {
            let mut data = self.data();
            data.last_task += 1;
            let task = Task {
                id: data.last_task,
                section,
                title: title.to_owned(),
                who,
                done: false,
                steps: Vec::new(),
            };
            data.tasks.push(task);
            data.last_task
        };
        self.topics.changed([Topic::List, Topic::Done]);
        id
    }

    pub fn add_step(&self, task: u32, title: &str) -> u32 {
        let id = {
            let mut data = self.data();
            data.last_step += 1;
            data.last_step
        };
        let step = Step {
            id,
            title: title.to_owned(),
            done: false,
        };
        self.change(task, |task| task.steps.push(step));
        self.topics.changed([Topic::Task(task)]);
        id
    }

    pub fn edit(&self, id: u32, title: &str, who: Option<Person>) {
        self.change(id, |task| {
            title.clone_into(&mut task.title);
            task.who = who;
        });
        self.topics.changed([Topic::Task(id), Topic::Whose]);
    }

    pub fn remove(&self, id: u32) {
        self.data().tasks.retain(|task| task.id != id);
        self.topics
            .changed([Topic::Task(id), Topic::List, Topic::Done]);
    }

    pub fn set_price(&self, price: Price) {
        self.data().price = price;
        self.topics.changed([Topic::Price]);
    }

    fn change(&self, id: u32, change: impl FnOnce(&mut Task)) {
        let mut data = self.data();
        let mut tasks = data.tasks.iter_mut();
        if let Some(task) = tasks.find(|task| task.id == id) {
            change(task);
        }
    }
}
