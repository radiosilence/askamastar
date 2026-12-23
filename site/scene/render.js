// Draws a scene in passes, each with other dice, and adds them up.

/** The text of a file, with others in it where it has an `#include`. */
async function source(name) {
  const text = await (await fetch(name)).text();
  const lines = text.split("\n").map((line) => {
    const [, other] = line.match(/^#include "(.+)"$/) ?? [];
    return other ? source(other) : line;
  });
  return (await Promise.all(lines)).join("\n");
}

export async function studio(scene) {
  const canvas = document.createElement("canvas");
  const gl = canvas.getContext("webgl2", { antialias: false });
  gl.getExtension("EXT_color_buffer_float");
  gl.getExtension("EXT_float_blend");
  const [trace, own] = await Promise.all([source("trace.glsl"), source(scene)]);
  const shader = (kind, text) => {
    const it = gl.createShader(kind);
    gl.shaderSource(it, text);
    gl.compileShader(it);
    if (!gl.getShaderParameter(it, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(it));
    return it;
  };
  const program = gl.createProgram();
  gl.attachShader(program, shader(gl.VERTEX_SHADER, `#version 300 es
    void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0, 1); }`));
  gl.attachShader(program, shader(gl.FRAGMENT_SHADER,
    `#version 300 es\nprecision highp float;\nprecision highp int;\n${trace.replace("SCENE", () => own)}`));
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program));
  gl.useProgram(program);
  const at = (name) => gl.getUniformLocation(program, name);

  /** What is seen of `layer` in `view`, as red, green, blue and how much of each dot it covers. */
  return async ({ layer, view, density = 2, passes = 256, from = 0, plan = false }) => {
    const [w, h] = [view[2] * density, view[3] * density].map(Math.round);
    const texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA32F, w, h);
    gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer());
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE);
    gl.uniform4fv(at("view"), view);
    gl.uniform1f(at("density"), density);
    gl.uniform1i(at("layer"), layer);
    gl.uniform1i(at("is_plan"), plan ? 1 : 0);
    const piece = 320;
    const one = new Float32Array(4);
    for (let nth = 0; nth < passes; nth++) {
      gl.uniform1i(at("nth"), from + nth);
      for (let y = 0; y < h; y += piece) {
        for (let x = 0; x < w; x += piece) {
          gl.viewport(x, y, Math.min(piece, w - x), Math.min(piece, h - y));
          gl.drawArrays(gl.TRIANGLES, 0, 3);
        }
      }
      // The processor is shared with the screen, so it is not given more than it can do at once.
      if (nth % 4 === 3) { gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.FLOAT, one); await new Promise((r) => setTimeout(r)); }
    }
    const data = new Float32Array(w * h * 4);
    gl.readPixels(0, 0, w, h, gl.RGBA, gl.FLOAT, data);
    if (gl.getError()) throw new Error("the processor gave up");
    for (let i = 0; i < data.length; i++) data[i] /= passes;
    return { w, h, data };
  };
}
