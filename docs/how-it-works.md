What happens between a change and the screen, for somebody who wants to know what a page costs, or why something was sent
and something else was not.

The figures are of [`examples/kitchen`](https://github.com/radiosilence/askamastar/tree/main/examples/kitchen), which the
[tutorial](crate::tutorial) builds. It lists what its database is asked beside the page, so each of them can be tried:

```sh
cargo run --example kitchen
```

# One drawing

<img alt="A browser asking for an address, a link that is pressed and a change to what the page shows all lead to load, which reads what is shown, and then to the view, which draws it. The first is answered with the page, the second with the page in place of the one shown, and the third with what differs." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/one-drawing.svg">

A page is loaded and drawn one way, whatever asked for it. [`load`](crate::Page::load) reads what the address shows, and
the view is drawn from that and nothing else. A browser that asks for the address is sent the result. A page that a link
was pressed on is sent the same, and puts it in its own place. An open page whose data has changed is sent what differs
from the last drawing it had.

So there is one template to keep right, and a page that has been open for an hour shows what loading it again would.

# What is in what

<img alt="The kitchen's pass as papers inside one another. The page is the widest. In it are four stations and six tickets, and in the first ticket are how long it has waited, two dishes and a tally, each with what it follows. Below is the page's markup as one line of text, where dish 2 is a stretch of it, and new markup for that dish takes the stretch's place." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/tree.svg">

A [`Part`](crate::Part) is a view that can load itself. The template around it writes it as it would any value,
`{{ dish }}`, and nothing else says where it belongs. A page is drawn into one string, and each part notes how long that
was when it began to be written and when it ended. One that began and ended within another is inside it. The tree is the
one that the templates made this time, so a part that an `{% if %}` leaves out is not in it, and one that has moved to
another list is in that.

A filter, or a component that is written as one, has a say in what becomes of its block. One that writes something before
it and something after it, and the block itself straight on to the page, writes the same whatever a part in there says. The
part is noted where it came to, and can be loaded and sent by itself. A part can tell, because its first character is
written as a character: it comes to the page as one unless there is something on the way that looks at the text.

One that makes a string of its block, to trim it, write it twice or look for something in it, may write something else once
the part says something else. The part is then loaded with what is around it. So is one that is made into a string while
its page is loaded. One in a block that says nothing when the page is drawn is loaded by itself until it says something,
and what is around it once then, to find where that goes. The log names each of these, at `debug`.

A part is asked once what it [follows](crate::Part::changes), when it first appears on a page. The page keeps an index
from each topic to the parts that follow it, and is the only thing that the application tells, however many parts it has.

# From a press to the screen

<img alt="A window on the pass posts that dish 2 is cooking. The server writes that to the database, says that Dish(2) changed and finds who follows it: two windows, one on the pass and one on the grill. For each it reads dish 2, draws it, compares it with what is on the page and sends the one element." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/round.svg">

An action writes what it has to, and says which [topics](crate::Topics::changed) that changed. Each open page that follows
one of them wakes and finds in its index which of its parts it is for. Those are loaded, all at once, and drawn. The new
markup takes the place of the old by the stretch that was noted for it. Only the two stretches are compared, and what
differs between them is sent.

The first change is seen to at once, and those after it four times a second at most. Whatever is told in between is one
round, and loads each part once.

A page with no parts is the same thing with one: [`changes`](crate::Page::changes) says when, and the page is what is
loaded, drawn and compared.

The action's own answer says where to go next. Where that is the live page that the person is on, nothing is loaded for
it, since the page's stream is about to show what was done.

# What is loaded

<img alt="Five presses on the pass, each with the parts of the page that it loads, in red, and what it asks of the database. Start dish 2: dish 2. Cancel dish 3: pastry count and ticket 1. Ready dish 2: dish 2, grill count and tally 1. Serve ticket 1: open tickets. Take an order: open tickets, pastry count and ticket 22. Every other part is as it was." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/presses.svg">

A part that changed is loaded, and nothing around it is. If several have, and one is inside another, the outer one is
enough. A part that cannot be loaded, such as a dish that was cancelled a moment ago, leaves it to what it was in, and in
the end to the page.

What is inside a part that is loaded depends on how it was made:

- [`into_live`](crate::Part::into_live) is for what has been read already. A ticket reads its dishes in the same query as
  itself, so they are drawn again from that.
- [`live`](crate::Part::live) is for what a part reads for itself. If the page has it, and nothing that it follows has
  changed since it was loaded, its markup is taken as it is. Serving a ticket loads the list of tickets and finds all the
  others where they were.

If many of those that one load read have changed at once, more than 32 and more than one in 32, that is loaded in their
place. Marking a thousand messages as read is one query for each open page.

`tests/kitchen.rs` has each of these presses and its queries.

# How nothing is missed

<img alt="Three timelines of a part being read and drawn. A change told before the reading began is in what was read, so there is nothing to do. One told meanwhile may have come too late, so the part is read again. One told since is not in it, so the part is read again." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/moments.svg">

A part keeps the moment that it began to be loaded, and a change the moment that it was told. The part is loaded again if
anything it follows was told at that moment or after it. A change that comes in the middle of a load may or may not have
been read, so it counts. One that came before was read, and does not.

The same comparison is how [`live`](crate::Part::live) knows that a part is as it was. It can be made for
[topics](crate::Topics) and for [time](crate::every()), which remember. A stream, such as that of
[`watch`](crate::watch()), says that something changed only as it changes, so a part that follows one is loaded whenever
what is around it is. If that had read it already, by [`into_live`](crate::Part::into_live), it is loaded once more when
the part is first followed, for what may have changed in between.

# As a page opens

A page is loaded once to be shown, and its stream goes on from there. What was loaded is kept for ten seconds for the
browser that was sent it, which connects as soon as it shows it and names it by a number that no other page has. What has
changed in between is found as at any other time. A browser that comes later than that, or with other cookies or another
`Authorization` than it asked for the page with, has the page loaded again. Either way it is let in as for any page: `Cx` is
asked for again, and may refuse it.

A stream ends after a minute and the browser opens another, for which the page is loaded whole. If an application forgets
to tell of a change, or somebody may no longer see what they have open, that is how long it takes to come right. What the
page showed is kept for ten seconds as well, and it is sent what differs from that. Nothing is kept of a stream that was
cut, as by a tab that is hidden, a connection that is lost or a server that restarts: such a page is sent whole if anything
on it has changed.

Once all that a page and its parts follow has ended, as a stream does that has said all it had to, they are asked once more
what they follow. If nothing can still come, the page is told so and asks for nothing from then on.

# What is sent

<img alt="Two listings of the tickets, as they are on the page and as they are drawn now. Ticket 1 is gone and is removed. Ticket 4 is the same text and is passed over. In dish 9, on ticket 8, the button differs, which has no id, so dish 9 is sent. Ticket 22 is new and is sent." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/compare.svg">

The two texts are compared by the elements in them that have an `id`. Those that are the same text are passed over. One
that differs is looked into, and the smallest that holds the difference is sent. A new one is put next to its neighbour,
and one that is gone is removed. Where many in a list have changed, or saying each would be longer than the list, the list
is sent.

Datastar then changes the element with that `id` into the one it was sent, and leaves alone what is the same in both. The
button that was pressed keeps its focus, and a field what was being typed.

An `id` on the one element that a part draws is therefore what lets it be sent alone. Without one, or with one that is on
the page twice, the part is still all that is loaded and drawn, but the element around it that has one is sent. The log
names the parts this happens to, at `debug`.

# What it costs

One row of ten thousand changes, on one core of an M1 Pro (`cargo bench --bench rows`):

| | server | sent |
|---|--:|--:|
| The page as one view | 5.5 ms | 0.4 kB |
| The row as a part | 0.09 ms | 0.4 kB |

As one view, all of the rows are read, drawn and compared to find the one. As a part, the cost is the row's, and that of
moving what comes after it where it is longer or shorter than it was. A new row is 6 to 7 ms either way, since it is the
list that changed.

That is without a database. With one, the queries that are not made are most of what is saved.

An open page is kept in memory as text, with an entry for each part. A hundred rows as parts are about 70 kB for each
window that is open, and ten thousand are 8 MB. One that is sent to somebody who never connects, such as a crawler, is
kept for the ten seconds, and so is one whose window was closed as its stream ended. No more than 1024 of those are, and no
more than take 32 MB: the oldest makes room, and is loaded or sent whole if anybody comes for it.

# What it asks of an application

- A change is told once it can be read, so after a transaction is committed.
- A part follows all that it shows. Told of less, it is wrong until its page connects again.
- A part that only some people may see checks in its own `load` who this is for. What the page checks is not checked again
  for it.
- What is drawn from the data of several parts is a part as well, and follows what they do. The tally under each ticket
  is one: it counts the dishes, and is told when any of them is ready. A heading in the page itself that said how many
  dishes are ready would keep saying it as they changed.
