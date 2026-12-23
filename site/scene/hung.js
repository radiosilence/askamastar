// What the scenes have in common: paper that hangs from something under a row of lamps, all of which repeats every
// `PERIOD`. What it hangs from ends at 0, and the wall goes so far over it and under it.

import { clean } from "./clean.js";
import { agreed, at, between, lightOn, picture, shown } from "./develop.js";
import { studio } from "./render.js";

export const PERIOD = 720, OVER = 260, BELOW = 460;
export const LEFT = -PERIOD / 2;
/** Dots to a pixel of the page. */
export const SHARP = 1.5;
/** How long the paper is that a curl is drawn on. */
const LONG = 230;

// What every scene can draw. `FLAT` is white paper wherever a ticket could hang, and after `SLIP` are two more that are
// curled otherwise.
export const FLAT = 0, WALL = 1, LAMPS = 2, SLIP = 7;

/** Three ways to draw a scene. `care` is 1 for pictures that are kept, and less for a look at them. */
export async function drawer(scene, care) {
  const studied = await studio(scene);
  const draw = (what) => studied({ ...what, passes: Math.ceil(what.passes * care) });
  const careful = async (what) => {
    const drawings = [];
    for (let nth = 0; nth < 5; nth++) drawings.push(await draw({ ...what, from: nth * 10007 }));
    return agreed(drawings);
  };
  const smooth = async (what) =>
    clean(await careful({ density: SHARP, ...what }), await studied({ density: SHARP, ...what, passes: 24, plan: true }));
  return { draw, careful, smooth };
}

/** The light that falls on paper, as an image and as a picture, and the slips that hang in it. */
export async function lightAndSlips(by) {
  // It changes so little from one place to the next that a small picture is enough.
  const paper = await by.careful({ layer: FLAT, view: [LEFT, 0, PERIOD, BELOW], density: 0.25, passes: 2500 });
  const light = lightOn(paper);
  const { w, h, data } = light;
  const pictures = {
    light: picture(w, h, (x, y) => data.subarray((y * w + x) * 4, (y * w + x) * 4 + 3)),
    slip: await slip(by, SLIP, paper),
    "slip-loose": await slip(by, SLIP + 1, paper),
    "slip-tight": await slip(by, SLIP + 2, paper),
  };
  return { light, pictures };
}

/** The end of a slip that curls, beside the same paper hung flat, as the border of whatever is printed on one. */
async function slip({ draw }, layer, paper) {
  const top = 14 - LONG, density = 2, tooth = 9 * density, side = 24;
  const curled = await draw({ layer, view: [LEFT, top, PERIOD, 82], density, passes: 240 });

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
