//! Fields that several addresses share, which are in each as its own would be.

use askamastar::{Back, RouterExt, get, group, post};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::Request;
use serde::{Deserialize, Deserializer};
use tower::ServiceExt as _;

use crate::Tab;

/// On when it is sent with anything but `0`.
fn flag<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    String::deserialize(d).map(|text| text != "0")
}

#[group]
#[derive(Debug, PartialEq)]
struct Filter {
    q: String,
    #[serde(deserialize_with = "flag")]
    fav: bool,
    lossless: bool,
    from: Option<i32>,
    tags: Vec<String>,
    tab: Tab,
    #[default(50)]
    shown: u32,
    r#type: String,
}

#[group]
#[derive(Debug, PartialEq)]
struct Order {
    seed: Option<i64>,
}

#[get("/artists/{id}/albums")]
#[derive(Debug, PartialEq)]
struct Albums {
    id: u32,
    before: u32,
    #[group]
    filter: Filter,
    #[group]
    order: Order,
    #[default(1)]
    page: u32,
    year: Option<i32>,
    labels: Vec<String>,
}

/// The same with all of them its own.
#[get("/artists/{id}/albums")]
#[derive(Debug, PartialEq)]
struct Flat {
    id: u32,
    before: u32,
    q: String,
    #[serde(deserialize_with = "flag")]
    fav: bool,
    lossless: bool,
    from: Option<i32>,
    tags: Vec<String>,
    tab: Tab,
    #[default(50)]
    shown: u32,
    r#type: String,
    seed: Option<i64>,
    #[default(1)]
    page: u32,
    year: Option<i32>,
    labels: Vec<String>,
}

impl From<Albums> for Flat {
    fn from(at: Albums) -> Self {
        let Albums {
            id,
            before,
            filter,
            order: Order { seed },
            page,
            year,
            labels,
        } = at;
        Self {
            id,
            before,
            q: filter.q,
            fav: filter.fav,
            lossless: filter.lossless,
            from: filter.from,
            tags: filter.tags,
            tab: filter.tab,
            shown: filter.shown,
            r#type: filter.r#type,
            seed,
            page,
            year,
            labels,
        }
    }
}

async fn ask(app: &Router, address: &str) -> String {
    let request = Request::get(address).body(Body::empty()).unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    String::from_utf8(body.to_vec()).unwrap()
}

#[tokio::test]
async fn an_address_with_a_group_is_what_it_is_with_the_fields_one_by_one() {
    async fn grouped(at: Albums) -> String {
        // `Flat::from` is what sets its `from`.
        let flat: Flat = at.clone().into();
        format!("{at} {flat:?}")
    }
    async fn flat(at: Flat) -> String {
        format!("{at} {at:?}")
    }
    let grouped: Router = Router::new().handle(grouped);
    let flat: Router = Router::new().handle(flat);
    for search in [
        "",
        "?",
        "?page=2&q=a+b%26c&fav=1&lossless=true&from=-3&tags=x&tags=&tags=y&tab=notes&shown=7&type=ep&seed=9&before=4&year=1999&labels=l&labels=m",
        "?year=&labels=&q=&fav=0&lossless=false&from=&tags=&shown=50&page=1",
        "?q=a&fav&lossless=perhaps&from=x&shown=many&seed=z&year=then&labels=l&page=two&before=-1&tab=other",
        "?q=a&q=b&from=1&from=2&seed=1&page=3",
        "?id=8&filter=a&order=b&utm=c&q=d",
    ] {
        let address = format!("/artists/7/albums{search}");
        let read = ask(&grouped, &address).await;
        assert_eq!(read, ask(&flat, &address).await, "{search}");
        // And what it writes is read back as it was.
        let written = read.split(' ').next().unwrap();
        assert_eq!(ask(&grouped, written).await, read, "{search}");
    }
}

#[test]
fn a_group_is_set_as_any_field_is() {
    let filter = Filter::default().q("moss").tags(vec!["a".to_owned()]);
    let at = Albums::at(7).filter(&filter);
    assert_eq!(at.to_string(), "/artists/7/albums?q=moss&tags=a");
    assert_eq!(
        at.page(2).filter(at.filter.q("").from(Some(3))).to_string(),
        "/artists/7/albums?from=3&tags=a&page=2"
    );
    assert_eq!(Filter::default().shown, 50);
    assert_eq!(
        [Filter::Q, Filter::TYPE, Albums::PAGE],
        ["q", "type", "page"]
    );
}

/// Every address has a method of each of these names, which a field of its own would hide.
#[tokio::test]
async fn a_field_of_a_group_can_have_the_name_of_what_an_address_does() {
    #[group]
    #[derive(Debug)]
    struct Shape {
        form: String,
        at: Option<u32>,
        link: bool,
    }
    #[get("/shapes")]
    #[derive(Debug)]
    struct Shapes {
        #[group]
        shape: Shape,
    }
    async fn shapes(Shapes { shape }: Shapes) -> String {
        format!("{} {:?} {}", shape.form, shape.at, shape.link)
    }
    let at = Shapes::at().shape(Shape::default().form("round").at(Some(3)).link(true));
    assert_eq!(at.to_string(), "/shapes?form=round&at=3&link=true");
    let app: Router = Router::new().handle(shapes);
    assert_eq!(ask(&app, &at.to_string()).await, "round Some(3) true");
}

#[tokio::test]
async fn an_action_reads_a_group_of_the_page_it_was_asked_for_on() {
    #[post("/star")]
    struct Star;
    async fn star(back: Back, _: Star) -> String {
        format!("{:?}", back.at::<Albums>())
    }
    let app: Router = Router::new().handle(star);
    let at = Albums::at(7).filter(Filter::default().lossless(true).from(Some(3)));
    let request = Request::post("/star").header("referer", format!("https://example.org{at}"));
    let request = request.body(Body::empty()).unwrap();
    let response = app.oneshot(request).await.unwrap();
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    assert_eq!(body, format!("{:?}", Some(at)));
}
