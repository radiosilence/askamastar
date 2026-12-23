// The pictures of the room, as they are in `assets/scene/`.

import { clean } from "./clean.js";
import { agreed, exposed } from "./develop.js";
import { signed } from "./letters.js";
import { studio } from "./render.js";

/** What is seen in each: a layer of room.glsl, and its left, top, width and height. */
const PICTURES = {
  wide: { layer: 1, view: [-720, 720, 1440, 900], density: 1.5 },
  middle: { layer: 4, view: [-384, 0, 768, 1050], density: 1.5 },
  tall: { layer: 3, view: [-195, 0, 390, 1240], density: 2 },
  wall: { layer: 2, view: [-720, 330, 1440, 390], density: 1.25 },
};

/** `care` is 1 for the pictures that are kept, and less for a look at them. `only` leaves out all whose name it is not in. */
export async function pictures(care = 1, only = "") {
  const draw = await studio("room.glsl", signed("askamastar", 1240, 300));
  const all = {};
  for (const [name, what] of Object.entries(PICTURES)) {
    for (const evening of [false, true]) {
      const as = evening ? `${name}-evening` : name;
      if (!as.includes(only)) continue;
      const drawings = [];
      for (let nth = 0; nth < 5; nth++) {
        drawings.push(await draw({ ...what, evening, passes: Math.ceil(130 * care), from: nth * 10007 }));
      }
      const plan = await draw({ ...what, evening, passes: 24, plan: true });
      all[as] = exposed(clean(agreed(drawings), plan, 4), 1.3);
    }
  }
  return all;
}
