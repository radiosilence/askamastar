// The pictures that the kitchen is made of, as they are in `assets/scene/`.

import { at, between, blurred, exposed, picture, shown } from "./develop.js";
import { BELOW, LAMPS, LEFT, OVER, PERIOD, SHARP, WALL, drawer, lightAndSlips } from "./hung.js";

// What else kitchen.glsl can draw. `UNDER` is the wall under the star.
const COUNTER = 3, PRINTER = 4, STAR = 5, UNDER = 6;

/** `care` is 1 for the pictures that are kept, and less for a look at them. */
export async function pictures(care = 1) {
  const by = await drawer("kitchen.glsl", care);
  const { light, pictures } = await lightAndSlips(by);
  return {
    ...pictures,
    wall: await wall(by, light),
    lamps: exposed(await by.smooth({ layer: LAMPS, view: [LEFT, OVER, PERIOD, OVER + 1], passes: 260 })),
    // Both are a long way from the lamps.
    counter: exposed(await by.smooth({ layer: COUNTER, view: [LEFT, -420, PERIOD, 130], passes: 200 }), 2.6),
    printer: exposed(await by.smooth({ layer: PRINTER, view: [-170, -335, 340, 170], passes: 200 }), 2.4),
    star: await star(by),
  };
}

async function wall({ draw, smooth }, light) {
  const view = [LEFT, OVER, PERIOD, OVER + BELOW];
  const tiles = await smooth({ layer: WALL, view, passes: 260 });
  const glow = glowOf(await draw({ layer: LAMPS, view, density: 0.25, passes: 400 }));
  return picture(tiles.w, tiles.h, (x, y) => {
    const down = y / SHARP - OVER, i = (y * tiles.w + x) * 4;
    // It falls off into the dark before the counter, wherever that is on a page.
    const left = 1 - between(230, 445, down);
    return [0, 1, 2].map((channel) => {
      const much = tiles.data[i + channel] + glow((x * 0.25) / SHARP, (y * 0.25) / SHARP, channel);
      const over = down > 0 ? at(light, x / SHARP / 4, down / 4, channel) : 1;
      return Math.min(1, shown(much * left) / over);
    });
  });
}

/** More light than an eye or a lens can take spreads over what is beside it. */
function glowOf({ w, h, data }) {
  const bright = data.map((much, i) => (i % 4 === 3 ? 0 : Math.min(30, Math.max(0, much - 1))));
  const [near, far] = [2, 6.5].map((radius) => blurred({ w, h, data: bright }, radius));
  return (x, y, channel) => 0.05 * (at(near, x, y, channel) + at(far, x, y, channel));
}

/** With the shadow that it throws on the wall. */
async function star({ careful, smooth }) {
  const view = [-190, 20, 380, 430];
  const paper = await smooth({ layer: STAR, view, passes: 200 });
  const [dark, bright] = [await careful({ layer: UNDER, view, density: 1, passes: 300 }), await careful({ layer: WALL, view, density: 1, passes: 300 })].map(
    (image) => blurred(image, 2.5),
  );
  return picture(paper.w, paper.h, (x, y) => {
    const i = (y * paper.w + x) * 4, covers = Math.min(1, paper.data[i + 3]);
    const [u, v] = [x / SHARP, y / SHARP];
    const shadow = Math.max(0, 1 - shown(at(dark, u, v, 1)) / shown(at(bright, u, v, 1))) * Math.min(1, y / 60);
    const all = covers + shadow * (1 - covers);
    return [...[0, 1, 2].map((channel) => (shown(paper.data[i + channel] / (covers || 1)) * covers) / (all || 1)), all];
  });
}
