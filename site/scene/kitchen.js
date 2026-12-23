// The pictures that the kitchen is made of, as they are in `assets/scene/`.

import { clean } from "./clean.js";
import { agreed, at, between, blurred, exposed, lightOn, picture, shown } from "./develop.js";
import { studio } from "./render.js";

// What kitchen.glsl can draw. `FLAT` is white paper wherever a ticket could hang, and `UNDER` the wall under the star.
const FLAT = 0, WALL = 1, LAMPS = 2, COUNTER = 3, PRINTER = 4, STAR = 5, UNDER = 6, SLIP = 7;

// All of it repeats every `PERIOD`. The edge of the rail is at 0, and the wall goes so far over it and under it.
const PERIOD = 720, OVER = 260, BELOW = 460;
const LEFT = -PERIOD / 2;
/** How long the paper is that a curl is drawn on. */
const LONG = 230;
/** Dots to a pixel of the page. */
const SHARP = 1.5;

/** `care` is 1 for the pictures that are kept, and less for a look at them. */
export async function pictures(care = 1) {
  const studied = await studio("kitchen.glsl");
  const draw = (what) => studied({ ...what, passes: Math.ceil(what.passes * care) });
  const careful = async (what) => {
    const drawings = [];
    for (let nth = 0; nth < 5; nth++) drawings.push(await draw({ ...what, from: nth * 10007 }));
    return agreed(drawings);
  };
  const smooth = async (what) =>
    clean(await careful({ density: SHARP, ...what }), await studied({ density: SHARP, ...what, passes: 24, plan: true }));
  const by = { draw, careful, smooth };

  // It changes so little from one place to the next that a small picture is enough.
  const paper = await careful({ layer: FLAT, view: [LEFT, 0, PERIOD, BELOW], density: 0.25, passes: 2500 });
  const light = lightOn(paper);
  return {
    light: picture(light.w, light.h, (x, y) => light.data.subarray((y * light.w + x) * 4, (y * light.w + x) * 4 + 3)),
    slip: await slip(by, SLIP, paper),
    "slip-loose": await slip(by, SLIP + 1, paper),
    "slip-tight": await slip(by, SLIP + 2, paper),
    wall: await wall(by, light),
    lamps: exposed(await smooth({ layer: LAMPS, view: [LEFT, OVER, PERIOD, OVER + 1], passes: 260 })),
    // Both are a long way from the lamps.
    counter: exposed(await smooth({ layer: COUNTER, view: [LEFT, -420, PERIOD, 130], passes: 200 }), 2.6),
    printer: exposed(await smooth({ layer: PRINTER, view: [-170, -335, 340, 170], passes: 200 }), 2.4),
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

/** The end of a slip that curls, beside the same paper hung flat, as the border of whatever is printed on one. */
async function slip({ careful }, layer, paper) {
  const top = 14 - LONG, density = 2, tooth = 9 * density, side = 24;
  const curled = await careful({ layer, view: [LEFT, top, PERIOD, 82], density, passes: 40 });

  // Every tooth is under another part of the lamps. What they have in common is their shape.
  const covers = new Float32Array(tooth * curled.h), shade = [];
  for (let y = 0; y < curled.h; y++) {
    const down = y / density - top;
    let all = 0, much = 0;
    for (let x = 0; x < curled.w; x++) {
      const i = (y * curled.w + x) * 4, covered = curled.data[i + 3];
      covers[y * tooth + (x % tooth)] += (covered * tooth) / curled.w;
      if (covered < 0.5) continue;
      const flat = at(paper, x / density / 4, down / 4, 1);
      all += (shown(curled.data[i + 1] / covered) / shown(flat)) ** 0.72;
      much++;
    }
    // It begins as flat as what is above it.
    shade.push(1 + ((much ? all / much : 1) - 1) * between(26, 66, y));
  }

  const wide = side * 2 + tooth * 2;
  return picture(wide, curled.h, (x, y) => {
    // The edge towards the light has some of it, and the other is in the dark.
    const edge = x < 2 ? 1.04 : x >= wide - 2 ? 0.84 : 1;
    const white = Math.min(1, shade[y] * 0.93 * edge);
    return [white, white, white, covers[y * tooth + (x % tooth)]];
  });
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
