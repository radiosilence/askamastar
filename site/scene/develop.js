// Makes pictures of what `render.js` counted. An image here is `{ w, h, data }`, with four numbers to a dot: red, green
// and blue, as much as there is of each, and how much of the dot is covered.
//
// The page is lit after it is drawn. Tickets are elements of plain white paper, and over them lies a picture of the light
// that falls where they hang, with `mix-blend-mode: multiply`. It covers the wall between them too, so the wall is
// divided by that light first.

/** Bright light is told apart from brighter for as long as it can be, as on film. */
const film = (much) => {
  const x = much * 0.8;
  return Math.min(1, (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14));
};
const encoded = (x) => (x <= 0.0031308 ? 12.92 * x : 1.055 * x ** (1 / 2.4) - 0.055);

/** What the screen is told to show for so much light, from 0 to 1. */
export const shown = (much) => encoded(film(Math.max(0, much)));

/** From 0 to 1 as `x` goes from `from` to `to`, slowly at either end. */
export function between(from, to, x) {
  const part = Math.min(1, Math.max(0, (x - from) / (to - from)));
  return part * part * (3 - 2 * part);
}

/** How light the dot is that begins at `i`. */
export const lightness = (data, i) => data[i] * 0.3 + data[i + 1] * 0.6 + data[i + 2] * 0.1;

/** What an image has at `x`, `y`, between its dots too. It goes on to either side as it began. */
export function at({ w, h, data }, x, y, channel) {
  const u = x - 0.5, v = Math.min(h - 1.001, Math.max(0, y - 0.5));
  const column = Math.floor(u), row = Math.floor(v);
  const dot = (a, b) => data[(b * w + (((a % w) + w) % w)) * 4 + channel];
  const along = (b) => dot(column, b) * (1 - (u - column)) + dot(column + 1, b) * (u - column);
  return along(row) * (1 - (v - row)) + along(row + 1) * (v - row);
}

/** White paper where the most light falls is as white as the screen goes. With less it is warmer, and less dark than it
 *  would be, since it is read. */
export function lightOn(paper) {
  const { w, h, data } = blurred(paper, 3);
  let most = 0;
  for (let i = 0; i < data.length; i += 4) most = Math.max(most, lightness(data, i));

  const light = new Float32Array(data.length);
  for (let i = 0; i < data.length; i += 4) {
    const part = shown(lightness(data, i)) / shown(most);
    light.set([part ** 0.72, part ** 0.82, part ** 0.98, 1], i);
  }
  return { w, h, data: light };
}

export function blurred({ w, h, data }, radius) {
  const reach = Math.ceil(radius) * 3;
  const kernel = Array.from({ length: reach * 2 + 1 }, (_, i) => Math.exp(-((i - reach) ** 2) / (2 * radius ** 2)));
  const all = kernel.reduce((a, b) => a + b);
  const across = new Float32Array(data.length), out = new Float32Array(data.length);

  const add = (to, target, from, source, much) => {
    for (let channel = 0; channel < 4; channel++) target[to + channel] += source[from + channel] * much;
  };
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      for (let k = -reach; k <= reach; k++) {
        const beside = (((x + k) % w) + w) % w;
        add((y * w + x) * 4, across, (y * w + beside) * 4, data, kernel[k + reach] / all);
      }
    }
  }
  for (let y = 0; y < h; y++) {
    for (let k = -reach; k <= reach; k++) {
      const above = Math.min(h - 1, Math.max(0, y + k));
      for (let x = 0; x < w; x++) add((y * w + x) * 4, out, (above * w + x) * 4, across, kernel[k + reach] / all);
    }
  }
  return { w, h, data: out };
}

/** Of several drawings of the same, for each dot what most of them say, so that a stray spark is in none. */
export function agreed(drawings) {
  const [{ w, h }] = drawings, middle = drawings.length >> 1;
  const data = new Float32Array(w * h * 4);
  for (let i = 0; i < data.length; i++) {
    const said = drawings.map((drawing) => drawing.data[i]).sort((a, b) => a - b);
    data[i] = (said[middle - 1] + said[middle] + said[middle + 1]) / 3;
  }
  return { w, h, data };
}

/** A canvas of `w` by `h`. `dot` gives each its red, green, blue and how much it covers, from 0 to 1. */
export function picture(w, h, dot) {
  const canvas = document.createElement("canvas");
  Object.assign(canvas, { width: w, height: h });
  const context = canvas.getContext("2d"), image = context.createImageData(w, h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const [r, g, b, covers = 1] = dot(x, y);
      image.data.set([r, g, b, covers].map((part) => Math.round(part * 255)), (y * w + x) * 4);
    }
  }
  context.putImageData(image, 0, 0);
  return canvas;
}

/** A picture of an image that was exposed for `longer`, clear where there is nothing. */
export function exposed({ w, h, data }, longer = 1) {
  return picture(w, h, (x, y) => {
    const i = (y * w + x) * 4, covers = Math.min(1, data[i + 3]);
    return [...[0, 1, 2].map((channel) => shown((data[i + channel] * longer) / (covers || 1))), covers];
  });
}
