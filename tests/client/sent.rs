//! What a page was sent, by the `id`s of it.

/// The elements that are `said`, but for those inside another, and after them what is to be removed, as `no` and its
/// `id`. The whole page is `page`.
pub fn sent(said: &str) -> Vec<String> {
    let (mut elements, mut removed) = (Vec::new(), Vec::new());
    for event in said.split("\n\n") {
        if event.contains("data: mode remove") {
            let (_, id) = event.split_once("selector [id=\"").unwrap();
            removed.push(format!("no {}", id.split_once('"').unwrap().0));
            continue;
        }
        if event.contains("<!doctype") {
            elements.push("page".to_owned());
            continue;
        }
        let mut depth = 0_u32;
        for tag in event.split('<').skip(1) {
            if tag.starts_with('/') {
                depth -= 1;
                continue;
            }
            if depth == 0 {
                let (_, id) = tag.split_once("id=\"").unwrap();
                elements.push(id.split_once('"').unwrap().0.to_owned());
            }
            // It has no end.
            if !tag.starts_with("input") {
                depth += 1;
            }
        }
    }
    elements.extend(removed);
    elements
}
