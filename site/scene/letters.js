// Letters that a scene can have in solid form.

/** How far each dot is from the edge of `text`, less than nothing inside, in dots, from the lowest
 *  row up. */
export function signed(text, w, h) {
  const canvas = Object.assign(document.createElement("canvas"), { width: w, height: h });
  const context = canvas.getContext("2d", { willReadFrequently: true });
  context.font = `700 ${h * 0.74}px "Helvetica Neue"`;
  context.letterSpacing = "-2px";
  const much = (w - 40) / context.measureText(text).width;
  context.setTransform(much, 0, 0, much, 20, h * 0.72);
  context.fillText(text, 0, 0);
  const covers = context.getImageData(0, 0, w, h).data;
  const inside = distances(w, h, (i) => 1 - covers[i * 4 + 3] / 255);
  const outside = distances(w, h, (i) => covers[i * 4 + 3] / 255);
  const data = new Float32Array(w * h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) data[(h - 1 - y) * w + x] = outside[y * w + x] - inside[y * w + x];
  }
  return { w, h, data };
}

/** From each dot to the nearest where `there` is over a half (Felzenszwalb and Huttenlocher). */
function distances(w, h, there) {
  const FAR = 1e10, grid = new Float64Array(w * h);
  for (let i = 0; i < grid.length; i++) {
    const a = there(i);
    grid[i] = a >= 1 ? 0 : a > 0 ? Math.max(0, 0.5 - a) ** 2 : FAR;
  }
  const line = (from, step, n) => {
    const f = Float64Array.from({ length: n }, (_, i) => grid[from + i * step]);
    const v = new Int32Array(n), z = new Float64Array(n + 1);
    let k = 0;
    z[0] = -FAR;
    z[1] = FAR;
    for (let q = 1; q < n; q++) {
      let s;
      do { s = (f[q] + q * q - f[v[k]] - v[k] * v[k]) / (2 * q - 2 * v[k]); } while (s <= z[k] && --k > -1);
      k++;
      v[k] = q;
      z[k] = s;
      z[k + 1] = FAR;
    }
    k = 0;
    for (let q = 0; q < n; q++) {
      while (z[k + 1] < q) k++;
      grid[from + q * step] = (q - v[k]) ** 2 + f[v[k]];
    }
  };
  for (let x = 0; x < w; x++) line(x, w, h);
  for (let y = 0; y < h; y++) line(y * w, 1, w);
  return grid.map(Math.sqrt);
}
