// Makes pictures of what `render.js` counted. An image here is `{ w, h, data }`, with four numbers to a dot: red, green
// and blue, as much as there is of each, and how much of the dot is covered.

/** Bright light is told apart from brighter for as long as it can be, as on film. */
const film = (much) => {
  const x = much * 0.8;
  return Math.min(1, (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14));
};
const encoded = (x) => (x <= 0.0031308 ? 12.92 * x : 1.055 * x ** (1 / 2.4) - 0.055);

/** What the screen is told to show for so much light, from 0 to 1. */
export const shown = (much) => encoded(film(Math.max(0, much)));

/** How light the dot is that begins at `i`. */
export const lightness = (data, i) => data[i] * 0.3 + data[i + 1] * 0.6 + data[i + 2] * 0.1;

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

/** An image as a canvas, exposed for `longer`. */
export function exposed({ w, h, data }, longer = 1) {
  const canvas = Object.assign(document.createElement("canvas"), { width: w, height: h });
  const context = canvas.getContext("2d"), image = context.createImageData(w, h);
  for (let i = 0; i < data.length; i += 4) {
    const [r, g, b] = [0, 1, 2].map((channel) => shown(data[i + channel] * longer) * 255);
    image.data.set([r, g, b, 255], i);
  }
  context.putImageData(image, 0, 0);
  return canvas;
}
