//! An evening at the kitchen, for the figures to be of: every ticket, count, question and answer in them is from here.

use std::time::Duration;

use tokio::time::Instant;

use crate::example::Kitchen;
use crate::example::kitchen::Stage;
use crate::example::kitchen::Station as At;
use crate::open::{Came, Open};
use crate::scene::{Dish, Moment, Press, Scene, Station, Ticket};

/// What becomes of table nine: how many minutes into it, what is posted and with what.
const STORY: [(u64, &str, &str); 5] = [
    (4, "/dishes/2/stage", "stage=cooking"),
    (9, "/dishes/3/cancel", ""),
    (13, "/dishes/2/stage", "stage=ready"),
    (14, "/tickets/1/serve", ""),
    (27, "/tickets", ""),
];

/// Reads what there is to see, and what has gone out since `before`.
async fn scene(kitchen: &Kitchen, before: &Scene) -> Scene {
    let mut now = Scene {
        served: before.served.clone(),
        ..Scene::default()
    };
    let gone = before.served.len() + before.tickets.len();
    let mut new = gone..;
    for id in kitchen.tickets().await {
        let (ticket, dishes) = kitchen.ticket(id).await.unwrap();
        let was = before.tickets.iter().find(|was| was.id == id);
        let dishes: Vec<_> = dishes.iter().map(dish).collect();
        now.tickets.push(Ticket {
            id,
            nth: was.map_or_else(|| new.next().unwrap(), |was| was.nth),
            table: ticket.table,
            minutes: ticket.ordered.elapsed().as_secs() / 60,
            ready: dishes.iter().filter(|dish| dish.stage == "ready").count(),
            dishes,
        });
    }
    let is_gone = |was: &&Ticket| now.tickets.iter().all(|ticket| ticket.id != was.id);
    let served: Vec<_> = before.tickets.iter().filter(is_gone).cloned().collect();
    now.served.extend(served);
    for station in [At::Grill, At::Pastry] {
        let dishes = kitchen.dishes_at(station).await;
        now.stations.push(Station {
            name: station.to_string(),
            dishes: dishes.iter().map(dish).collect(),
        });
    }
    now
}

fn dish(dish: &crate::example::kitchen::Dish) -> Dish {
    Dish {
        id: dish.id,
        table: dish.table,
        name: dish.name.to_owned(),
        stage: dish.stage.to_string(),
    }
}

/// What happens to table nine, as the page of the pass has it.
pub async fn story() -> Vec<Moment> {
    let mut pass = Open::new("/", 0).await;
    let mut moments = Vec::new();
    let began = Instant::now();
    let mut now = scene(&pass.kitchen, &Scene::default()).await;
    let first = pass.post("/tickets", "").await;
    now = add(&mut moments, &pass, now, first).await;
    for _ in 0..5 {
        pass.wait(Duration::from_secs(30)).await;
        pass.post("/tickets", "").await;
    }
    for (minute, action, form) in STORY {
        let at = began + Duration::from_secs(minute * 60 + 30);
        pass.wait(at - Instant::now()).await;
        now = scene(&pass.kitchen, &now).await;
        let came = pass.post(action, form).await;
        now = add(&mut moments, &pass, now, came).await;
    }
    moments
}

async fn add(moments: &mut Vec<Moment>, pass: &Open, before: Scene, came: Came) -> Scene {
    let now = scene(&pass.kitchen, &before).await;
    moments.push(Moment {
        before,
        now: now.clone(),
        asked: came.asked,
        sent: came.sent,
    });
    now
}

/// The ribeye is started while one window is on the pass and another on the grill.
pub async fn press() -> Press {
    let mut pass = Open::new("/", 6).await;
    let mut grill = Open::of(pass.kitchen.clone(), "/stations/grill").await;
    pass.kitchen.step(2, Stage::Cooking);
    let (pass, grill) = tokio::join!(pass.comes(), grill.comes());
    Press {
        asked: pass.asked,
        pass: pass.sent,
        grill: grill.sent,
    }
}

/// A ticket goes out, a dish on another is started and a third is ordered, all at once.
pub async fn difference() -> Moment {
    let mut pass = Open::new("/", 6).await;
    let kitchen = pass.kitchen.clone();
    kitchen.step(2, Stage::Ready);
    kitchen.step(3, Stage::Ready);
    pass.comes().await;
    let before = scene(&kitchen, &Scene::default()).await;
    kitchen.step(9, Stage::Cooking);
    kitchen.serve(1);
    kitchen.order();
    let came = pass.comes().await;
    let mut moments = Vec::new();
    add(&mut moments, &pass, before, came).await;
    moments.remove(0)
}

/// The first ten orders of an evening, each with its table.
pub async fn orders() -> Vec<(usize, Vec<String>)> {
    let kitchen = Kitchen::default();
    for _ in 0..10 {
        kitchen.order();
    }
    let evening = scene(&kitchen, &Scene::default()).await.tickets.into_iter();
    let names = |ticket: Ticket| ticket.dishes.into_iter().map(|dish| dish.name).collect();
    evening
        .map(|ticket| (ticket.table, names(ticket)))
        .collect()
}
