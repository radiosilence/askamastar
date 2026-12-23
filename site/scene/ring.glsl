// A ring at night in a wet city. The cards hang from its top rope, which is at 0, and she is on it. Two rows of lamps: the
// house's, warm, over the cards, and the city's, green, behind her.

const float PERIOD = 720.0;
const float PAPER = 22.0;
const vec2 EYE = vec2(-120.0, 1100.0);
const float HAZE = 0.00002;
const float BRIGHTEST = 14.0;

const int FLAT = 0, WALL = 1, LAMPS = 2, COUNTER = 3;
const int PRINTER = 4, HER = 5, MASK = 6;
const int SLIP = 7;
const float LONG = 230.0;

struct Lamp { vec3 at; float size; vec3 light; float weight; };
const vec3 HOUSE = vec3(1.0, 0.80, 0.52) * 560.0;
const vec3 CITY = vec3(0.10, 1.0, 0.55) * 620.0;
const vec3 HOUSE_AT = vec3(-60.0, 350.0, 300.0);
const vec3 CITY_AT = vec3(120.0, 250.0, -260.0);
const float LEDGE = -430.0;

/// One of the lamps, the nearer the likelier.
Lamp chosen(vec3 p, float u) {
  float middle = floor(p.x / PERIOD + 0.5);
  float all = 0.0, likely[6];
  vec3 at[6];
  for (int i = 0; i < 6; i++) {
    at[i] = (i < 3 ? HOUSE_AT : CITY_AT) + vec3((middle + float(i % 3) - 1.0) * PERIOD, 0, 0);
    vec3 to = at[i] - p;
    all += likely[i] = 1.0 / dot(to, to);
  }
  int it = 0;
  for (float left = u * all - likely[0]; left > 0.0 && it < 5; left -= likely[it]) it++;
  return Lamp(at[it], 24.0, it < 3 ? HOUSE : CITY, all / likely[it]);
}

/// The arena around, only seen in what shines: strips of light in the truss overhead, and the green of the street.
vec3 around_it(vec3 way) {
  float up = smoothstep(0.35, 0.6, way.y) * smoothstep(0.95, 0.7, way.y);
  float strip = smoothstep(0.10, 0.0, abs(nearest(way.x + way.z * 0.3, 0.42)) - 0.05);
  vec3 truss = vec3(1.0, 0.82, 0.56) * up * strip * (way.z > 0.0 ? 0.5 : 0.12);
  float street = smoothstep(0.32, 0.0, abs(way.y - 0.02)) * (way.z < 0.0 ? 0.5 : 0.035);
  return truss + vec3(0.06, 0.62, 0.34) * street + vec3(0.0012, 0.0030, 0.0024);
}

bool is_first = false;
int thing;
const int ROPE = 1, FAR = 2, TOP = 5, SHEET = 6, CASE = 7, CHANGED = 9;
const int LEATHER = 10, GEAR = 11, BOOT = 12, TAPE = 13, SKIN = 14, FACE = 15, HAIR = 16;

// ---- her ----

/// From `a` to `b`, as thick as `ra` at the one and `rb` at the other.
float limb(vec3 p, vec3 a, vec3 b, float ra, float rb) {
  vec3 pa = p - a, ba = b - a;
  float t = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
  return length(pa - ba * t) - mix(ra, rb, t);
}

float blend(float a, float b, float k) {
  float h = max(k - abs(a - b), 0.0) / k;
  return min(a, b) - h * h * k * 0.25;
}

float egg(vec3 p, vec3 r) {
  float k = length(p / r);
  return k * (k - 1.0) / length(p / (r * r));
}

const vec3 HEAD = vec3(-66, 197, 3);

/// Where `p` is on her head, whose face is towards positive `z`. She looks past whoever is reading.
vec3 on_face(vec3 p) {
  p -= HEAD;
  const float a = -0.86, b = 0.20;
  p = vec3(cos(a) * p.x + sin(a) * -p.z, p.y, sin(a) * p.x + cos(a) * p.z);
  return vec3(p.x, cos(b) * p.y - sin(b) * p.z, sin(b) * p.y + cos(b) * p.z);
}

/// One side of the coat, which the wind has. `side` is 1 for the one that is nearer.
float coat(vec3 p, float side) {
  float u = clamp((p.x + 34.0) / 250.0, 0.0, 1.2);
  float high = mix(162.0, 128.0, u) + 20.0 * sin(u * 5.2 + side) * u + (side > 0.0 ? 0.0 : 26.0 * u);
  float low = mix(52.0, 6.0 - 18.0 * side, smoothstep(0.0, 0.9, u)) + 12.0 * sin(u * 7.0 + side * 2.0) * u;
  float end = 190.0 + 26.0 * sin(p.y * 0.045 + side * 1.7) + side * 14.0;
  float edge = max(max(p.y - high, low - p.y), max(p.x - end, -34.0 - p.x));
  float fold = 11.0 * sin(p.x * 0.050 + p.y * 0.030 + side) + 5.0 * sin(p.x * 0.115 - p.y * 0.052 + side * 2.0) + 2.0 * sin(p.x * 0.02 + p.y * 0.19);
  float at = side * mix(25.0, 15.0, u) + fold * smoothstep(0.0, 0.45, u);
  return max(edge * 0.8, abs(p.z - at) * 0.62 - 0.8) * 0.8;
}

void nearer(inout float best, inout int what, float d, int is) {
  if (d < best) { best = d; what = is; }
}

float her(vec3 p, inout int what) {
  p -= vec3(0, 33, 19);
  float far = length(p - vec3(40, 110, 0)) - 210.0;
  if (far > 15.0) return far;
  float best = 1e9;

  // Her body, in what she fights in.
  float body = egg(p - vec3(4, 76, 0), vec3(21, 18, 21));
  body = blend(body, limb(p, vec3(0, 84, 0), vec3(-18, 116, 0), 17.0, 16.0), 14.0);
  body = blend(body, egg(p - vec3(-33, 142, 0), vec3(20, 27, 25)), 16.0);
  body = blend(body, limb(p, vec3(-42, 160, 0), vec3(-58, 182, 1), 11.0, 8.5), 10.0);
  float front = blend(limb(p, vec3(-2, 74, -12), vec3(-84, 84, -20), 17.0, 11.5), limb(p, vec3(-84, 84, -20), vec3(-48, 22, -15), 11.0, 8.0), 6.0);
  float back = blend(limb(p, vec3(8, 74, 12), vec3(-40, 58, 26), 18.0, 12.0), limb(p, vec3(-40, 58, 26), vec3(24, 34, 18), 11.0, 8.5), 6.0);
  nearer(best, what, blend(blend(body, front, 9.0), back, 9.0), GEAR);

  // Boots to under the knee, which stand on the rope.
  float boot = limb(p, vec3(-79, 72, -19.5), vec3(-46, 16, -14), 13.2, 9.2);
  boot = blend(boot, limb(p, vec3(-46, 10, -14), vec3(-72, 6, -12), 8.5, 6.5), 7.0);
  boot = min(boot, blend(limb(p, vec3(-30, 55, 25.5), vec3(25, 33, 18), 13.4, 9.6), limb(p, vec3(25, 27, 17), vec3(1, 5, 14), 9.0, 6.8), 7.0));
  boot = max(boot, -p.y - 1.0);
  nearer(best, what, boot, BOOT);
  // Pads on her knees.
  nearer(best, what, min(egg(p - vec3(-88, 87, -20), vec3(12, 14, 13.5)), egg(p - vec3(-45, 60, 27), vec3(13, 13, 14))), BOOT);

  // The arm that holds the rope, and the one that is out behind her.
  float sleeve = blend(limb(p, vec3(-44, 158, -22), vec3(-94, 112, -34), 13.0, 10.5), limb(p, vec3(-94, 112, -34), vec3(-104, 62, -26), 11.0, 11.0), 6.0);
  sleeve = min(sleeve, blend(limb(p, vec3(-34, 158, 24), vec3(20, 142, 46), 13.5, 11.0), limb(p, vec3(20, 142, 46), vec3(54, 170, 46), 11.0, 11.5), 6.0));
  // The collar stands up around her neck.
  float collar = max(abs(limb(p, vec3(-40, 160, 0), vec3(-55, 186, 2), 21.0, 23.0)) - 1.0, dot(p - vec3(-47, 174, 1), normalize(vec3(-0.75, 0.55, 0.25))) - 6.0);
  collar = max(collar, dot(p - vec3(-53, 188, 2), normalize(vec3(-0.35, 1.0, 0.0))));
  sleeve = min(sleeve, collar * 0.8);
  nearer(best, what, sleeve, LEATHER);
  // On her back it is as close as a second skin, and from there the wind has it.
  float worn = max(body - 3.5, -dot(p - vec3(-22, 110, 0), normalize(vec3(1.0, 0.42, 0.0))));
  nearer(best, what, min(worn, min(coat(p, 1.0), coat(p, -1.0))), LEATHER);

  float tape = min(limb(p, vec3(-103, 62, -26), vec3(-103, 18, -12), 7.4, 6.4), limb(p, vec3(52, 168, 46), vec3(76, 190, 44), 7.6, 6.8));
  nearer(best, what, tape, TAPE);
  float hand = blend(egg(p - vec3(-103, 7, -4), vec3(8.0, 8.5, 9.5)), limb(p, vec3(-106, 6, 5), vec3(-105, -9, 13), 3.6, 3.0), 4.0);
  hand = min(hand, blend(hand, limb(p, vec3(-99, 6, 5), vec3(-98, -9, 13), 3.6, 3.0), 2.0));
  hand = min(hand, blend(egg(p - vec3(82, 196, 44), vec3(9, 8.5, 9)), limb(p, vec3(84, 200, 48), vec3(94, 199, 50), 3.4, 2.8), 4.0));
  nearer(best, what, hand, SKIN);

  // Her head, all of it under the mask but for her chin, and her hair in a braid.
  vec3 q = on_face(p);
  float head = blend(egg(q - vec3(0, 3, -2), vec3(17.0, 20.5, 20.0)), egg(q - vec3(0, -11, 6), vec3(10.5, 11.5, 11.0)), 9.0);
  head = blend(head, limb(q, vec3(0, -1, 17), vec3(0, -5, 19.5), 2.4, 2.6), 4.0);
  nearer(best, what, head, FACE);
  // A blade stands off the mask over each eye.
  vec3 m = vec3(abs(q.x), q.yz);
  float blade = limb(m, vec3(5, 7, 17.5), vec3(20, 19, 4), 2.6, 1.0);
  blade = min(blade, limb(m, vec3(19, 19, 5), vec3(23, 33, -8), 1.9, 0.4));
  nearer(best, what, blade, FACE);
  float braid = 1e9;
  vec3 last = vec3(-50, 206, -4);
  for (int i = 1; i <= 8; i++) {
    float t = float(i) / 8.0;
    vec3 next = vec3(mix(-50.0, 92.0, t), 206.0 + 46.0 * sin(t * 2.6) - 8.0 * t, -4.0 - 14.0 * t + 6.0 * sin(t * 7.0));
    braid = min(braid, limb(p, last, next, mix(7.5, 2.2, t - 0.125), mix(6.6, 1.4, t)));
    last = next;
  }
  braid += 0.9 * sin(p.x * 0.55 + abs(p.z + 8.0) * 0.5);
  nearer(best, what, braid * 0.7, HAIR);
  return best;
}

// ---- where she is ----

/// Paper that hangs from the rope, and curls at the end.
float sheet(vec3 p) {
  float tight = layer == SLIP ? 62.0 : layer == SLIP + 1 ? 100.0 : 40.0;
  vec2 q = vec2(p.y + LONG, p.z - PAPER);
  if (q.x > 0.0) return max(abs(q.y) - 0.35, p.y - 4.0);
  vec2 k = vec2(-q.x, tight - q.y);
  float end = 56.0 / tight, turn = atan(k.x, k.y);
  return (turn < end ? abs(length(k) - tight) : length(k - tight * vec2(sin(end), cos(end)))) - 0.35;
}

/// Three ropes, each wound with tape.
float ropes(vec3 p) {
  float wound = 0.5 * abs(sin((p.x + p.y * 0.7) * PI / 24.0));
  float d = length(p.yz - vec2(17.0, 17.0)) - 15.5;
  d = min(d, length(p.yz - vec2(-150.0, 4.0)) - 13.0);
  d = min(d, length(p.yz - vec2(-310.0, 4.0)) - 13.0);
  return d + wound;
}

float map(vec3 p) {
  float best = 1e9;
  if (layer == HER) {
    int what = GEAR;
    best = her(p, what);
    thing = what;
    if (is_first) return best * 0.9;
  }
  if (layer >= SLIP) {
    best = sheet(p) * 0.9;
    thing = SHEET;
    if (is_first) return best;
  }
  if (!is_first || layer == LAMPS) {
    float d = ropes(p) * 0.95;
    if (d < best) { best = d; thing = ROPE; }
  }
  return best;
}

Material material(vec3 p, vec3 n) {
  Material m = Material(vec3(0.03), 0.0, vec2(0.02), vec3(0), vec3(0), 0.0);
  vec3 h = p - vec3(0, 33, 19);
  if (thing == ROPE) {
    m.color = vec3(0.012, 0.016, 0.015);
    m.rough = vec2(0.16);
    m.tilt = vec3(noise(p.xy * 0.4) - 0.5, noise(p.yz * 0.6) - 0.5, 0) * 0.05;
  } else if (thing == LEATHER) {
    m.color = vec3(0.010, 0.012, 0.012);
    m.rough = vec2(0.19);
    m.tilt = vec3(noise(h.xy * 0.16) - 0.5, noise(h.yx * 0.16 + 7.0) - 0.5, 0) * 0.22;
  } else if (thing == GEAR) {
    m.color = vec3(0.020, 0.024, 0.023);
    m.rough = vec2(0.30);
  } else if (thing == BOOT) {
    // Laced in the colour of her mask.
    float lace = smoothstep(0.35, 0.15, abs(nearest(h.y + abs(h.z) * 0.4, 7.0)) - 0.6);
    m.color = vec3(0.014, 0.016, 0.016);
    m.rough = vec2(0.10);
    if (h.y < 60.0 && h.y > 14.0) m.color = mix(m.color, vec3(0.01, 0.50, 0.26), lace * smoothstep(0.55, 0.85, -n.x + n.y * 0.3));
  } else if (thing == TAPE) {
    m.color = vec3(0.80, 0.78, 0.72) * (0.72 + 0.28 * smoothstep(0.0, 0.5, abs(nearest(h.y * 0.9 + h.x * 0.5, 5.0)) - 0.2));
    m.metal = -1.0;
  } else if (thing == SKIN) {
    m.color = vec3(0.36, 0.20, 0.12);
    m.rough = vec2(0.35);
  } else if (thing == HAIR) {
    m.color = vec3(0.012);
    m.rough = vec2(0.22);
  } else if (thing == FACE) {
    vec3 q = on_face(h);
    float x = abs(q.x);
    float eye = max(abs(q.y - 2.5 - (x - 8.0) * 0.42) - 2.7 * smoothstep(14.5, 6.0, x), abs(x - 8.2) - 5.6);
    float chin = q.y + 11.5 + x * 0.25;
    float mark = abs(q.y - 11.0 - x * 0.9) - 2.2;
    m.color = vec3(0.012, 0.56, 0.30);
    m.rough = vec2(0.09);
    if (mark < 0.0 || q.z < -4.0) m.color = vec3(0.014, 0.020, 0.018);
    if (chin < 0.0 && q.z > 0.0) { m.color = vec3(0.36, 0.20, 0.12); m.rough = vec2(0.35); }
    if (eye < 1.3 && q.z > 4.0) m.color = vec3(0.75, 0.74, 0.68);
    if (eye < 0.0 && q.z > 4.0) { m.color = vec3(0.004); m.light = vec3(1.0, 0.86, 0.60) * 0.9; }
  } else if (thing == SHEET || thing == CHANGED) {
    m.color = vec3(0.9);
    m.metal = -1.0;
    m.through = 0.12;
    m.tilt = vec3(noise(p.xy * 0.045) - 0.5, noise(p.yx * 0.05 + 9.0) - 0.5, 0) * 0.05;
  }
  return m;
}
