// Takes the grain of chance out of an image that was counted by throwing dice.

import { lightness } from "./develop.js";

/** How much less a dot counts for being of another thing, or turned another way, than the one that it is near. */
const OF_THE_PLAN = [60, 60, 30, 60];
const OF_THE_LIGHT = 7;

/** Each dot of `image` becomes what those near it have, as far as they are of the same thing, turned the same way and
 *  about as light. `plan` says of each dot what it is of and how that is turned. */
export function clean({ w, h, data }, plan, reach = 5) {
  const out = new Float32Array(data.length);
  const about = lightAbout({ w, h, data });

  const near = [];
  for (let v = -reach; v <= reach; v++) {
    for (let u = -reach; u <= reach; u++) near.push([u, v, Math.exp((-2 * (u * u + v * v)) / reach ** 2)]);
  }

  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const here = y * w + x, sum = [0, 0, 0];
      let all = 0;
      for (const [u, v, much] of near) {
        if (y + v < 0 || y + v >= h) continue;
        const there = (y + v) * w + ((x + u + w) % w);
        let unlike = OF_THE_LIGHT * (about[here] - about[there]) ** 2;
        for (let k = 0; k < 4; k++) unlike += OF_THE_PLAN[k] * (plan.data[here * 4 + k] - plan.data[there * 4 + k]) ** 2;
        const weight = much * Math.exp(-unlike);
        for (let k = 0; k < 3; k++) sum[k] += data[there * 4 + k] * weight;
        all += weight;
      }
      out.set([sum[0] / all, sum[1] / all, sum[2] / all, data[here * 4 + 3]], here * 4);
    }
  }
  return { w, h, data: out };
}

/** How light it is around each dot, as an eye has it, which tells twice as much apart from half as much. */
function lightAbout({ w, h, data }) {
  const about = new Float32Array(w * h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      let sum = 0, all = 0;
      for (let v = Math.max(0, y - 1); v <= Math.min(h - 1, y + 1); v++) {
        for (let u = -1; u <= 1; u++) {
          sum += Math.log(0.004 + lightness(data, (v * w + ((x + u + w) % w)) * 4));
          all++;
        }
      }
      about[y * w + x] = sum / all;
    }
  }
  return about;
}
