// The pictures that the ring is made of, as they are in `assets/ring/`. Those that it has the names of are shown in place of
// the kitchen's, and the rest of the kitchen is the same.

import { at, between, exposed, picture, shown } from "./develop.js";
import { BELOW, LAMPS, LEFT, OVER, PERIOD, WALL, drawer, lightAndSlips } from "./hung.js";

const HER = 5, MASK = 6;

/** The city repeats more seldom than what hangs in front of it, and goes higher. */
const WIDE = 1440, HIGH = 440;

export async function pictures(care = 1) {
  const by = await drawer("ring.glsl", care);
  const { light, pictures } = await lightAndSlips(by);
  return {
    ...pictures,
    wall: await city(by, light),
    lamps: exposed(await by.smooth({ layer: LAMPS, view: [LEFT, OVER, PERIOD, OVER + 1], passes: 260 })),
    her: exposed(await by.smooth({ layer: HER, view: [-52, 345, 544, 375], passes: 300 })),
    star: exposed(await by.smooth({ layer: MASK, view: [-190, 4, 380, 430], passes: 260 }), 1.3),
  };
}

async function city({ draw }, light) {
  const far = await draw({ layer: WALL, view: [-WIDE / 2, HIGH, WIDE, HIGH + BELOW], density: 1, passes: 200 });
  return picture(far.w, far.h, (x, y) => {
    const down = y - HIGH, i = (y * far.w + x) * 4;
    // It comes out of the dark, and falls off into it again before the counter.
    const left = between(-HIGH, 90 - HIGH, down) * (1 - between(230, 445, down));
    return [0, 1, 2].map((channel) => {
      const over = down > 0 ? at(light, x / 4, down / 4, channel) : 1;
      return Math.min(1, shown(far.data[i + channel] * left) / over);
    });
  });
}
