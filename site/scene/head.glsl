// Her head: the mask of two blades, which the logo is drawn after, and her hair in a plait. A point on it is `on_face`.

/// How far it is to a flat piece with three corners.
float blade(vec3 p, vec3 a, vec3 b, vec3 c) {
  vec3 ba = b - a, pa = p - a, cb = c - b, pb = p - b, ac = a - c, pc = p - c, n = cross(ba, ac);
  if (dot(cross(ba, n), pa) > 0.0 && dot(cross(cb, n), pb) > 0.0 && dot(cross(ac, n), pc) > 0.0)
    return abs(dot(n, pa)) / length(n);
  return min(limb(p, a, b, 0.0, 0.0), min(limb(p, b, c, 0.0, 0.0), limb(p, c, a, 0.0, 0.0)));
}

float skull(vec3 q) {
  vec3 m = vec3(sqrt(q.x * q.x + 0.4), q.yz);
  float d = blend(egg(q - vec3(0, 4.5, -3), vec3(15.2, 17.5, 18.0)), egg(q - vec3(0, -3, 5), vec3(11.6, 14.0, 12.0)), 7.0);
  d = blend(d, limb(m, vec3(9.6, -7.5, -1.0), vec3(1.6, -16.6, 10.4), 3.6, 3.0), 6.0);
  d = blend(d, limb(q, vec3(0, 3, 16.0), vec3(0, -4.4, 19.4), 1.4, 2.0), 3.0);
  // Her lips, which are shut.
  d = blend(d, limb(m, vec3(0, -9.7, 16.6), vec3(4.0, -10.6, 14.2), 1.3, 0.6), 1.0);
  return blend(d, limb(m, vec3(0, -12.4, 16.0), vec3(3.2, -12.0, 14.2), 1.5, 0.6), 1.0);
}

/// Three strands about a line that the wind has.
float plait(vec3 p) {
  float best = 1e9, along = 0.0, part = 0.0;
  vec3 last = vec3(-56, 200, -4), at = vec3(0);
  for (int i = 1; i <= 12; i++) {
    float t = float(i) / 12.0;
    vec3 next = vec3(mix(-56.0, 96.0, t), 200.0 + 54.0 * sin(t * 2.1) + 8.0 * sin(t * 6.0), -4.0 - 20.0 * t + 5.0 * sin(t * 7.0));
    vec3 way = next - last, w = p - last;
    float far = length(way), s = clamp(dot(w, way) / (far * far), 0.0, 1.0);
    w -= way * s;
    if (length(w) < best) {
      best = length(w);
      part = t - (1.0 - s) / 12.0;
      at = vec3(along + s * far, dot(w, normalize(vec3(-way.y, way.x, 0))), w.z);
    }
    along += far;
    last = next;
  }
  float thick = mix(1.0, 0.36, part);
  if (best > 14.0) return best - 9.0;
  float d = 1e9;
  for (int i = 0; i < 3; i++) {
    float turn = at.x * 0.30 + float(i) * 2.0944;
    d = min(d, length(at.yz - thick * vec2(4.3 * sin(turn), 2.6 * sin(2.0 * turn))) - 3.3 * thick);
  }
  // A band where it ends, and a tuft after it.
  return part > 0.985 ? max(d, best - 1.5) : d;
}

void her_head(vec3 p, inout float best, inout int what) {
  vec3 q = on_face(p);
  nearer(best, what, skull(q), FACE);
  vec3 m = vec3(abs(q.x), q.yz);
  const vec3 BROW = vec3(2.0, 4.5, 18.6), SIDE = vec3(16.0, 6.0, 5.0), TIP = vec3(23.0, 35.0, -9.0);
  nearer(best, what, blade(m, BROW, SIDE, TIP) - 0.55, FACE);
  nearer(best, what, limb(m, BROW + vec3(1.0, 1.0, -1.2), TIP, 0.95, 0.75), MASK_EDGE);
  nearer(best, what, plait(p) * 0.7, HAIR);
}

void face(vec3 p, inout Material m) {
  vec3 q = on_face(p);
  float x = abs(q.x);
  float eye = max(abs(q.y - 1.5 - (x - 8.0) * 0.45) - 2.5 * smoothstep(14.0, 6.0, x), abs(x - 7.6) - 5.2);
  float mouth = length(vec2(x / 5.6, (q.y + 11.4) / 4.1)) - 1.0;
  m.color = JADE;
  m.rough = vec2(0.08);
  // Black from the brow up and at the back, in a point down to the nose, and black over her jaw.
  bool is_black = q.y > 9.0 + x * 0.55 - 5.0 * smoothstep(5.0, 0.0, x) || q.z < -3.0 || q.y < -7.2 + 2.4 * smoothstep(0.0, 6.0, x) - x * 0.35;
  if (is_black) m.color = vec3(0.008, 0.011, 0.010);
  if (q.z > 0.0 && mouth < 0.0) { m.color = OWN; m.rough = vec2(0.35); }
  if (q.z > 0.0 && x < 4.2 && abs(q.y + 11.2) < 1.9 - 0.09 * x * x) m.color = vec3(0.19, 0.085, 0.07);
  if (abs(q.y + 11.15) < 0.22 && x < 4.4 && q.z > 0.0) m.color = vec3(0.04, 0.015, 0.012);
  if (eye < 1.1 && q.z > 3.0) m.color = vec3(0.004);
  if (eye < 0.0 && q.z > 3.0) m.light = vec3(1.0, 0.90, 0.70) * 1.3;
}
