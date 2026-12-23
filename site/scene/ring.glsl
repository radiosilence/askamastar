// A ring at night in a wet city. Tickets hang from its top rope, the lower edge of which is at 0, and she is on it. There
// are two rows of lamps: the house's, warm, over the tickets, and the city's, green, from behind.

const float PERIOD = 720.0;
const float PAPER = 22.0;
const vec2 EYE = vec2(-120.0, 1100.0);
const float HAZE = 0.0000015;
const float BRIGHTEST = 14.0;

const int FLAT = 0, WALL = 1, LAMPS = 2; // white paper, what is behind, and the rope that hides the lamps
const int HER = 5, MASK = 6;
const int SLIP = 7; // and two more that are curled otherwise
const float LONG = 230.0;

struct Lamp { vec3 at; float size; vec3 light; float weight; };
const vec3 HOUSE = vec3(1.0, 0.76, 0.44) * 330.0;
const vec3 CITY = vec3(0.05, 1.0, 0.46) * 620.0;
const vec3 HOUSE_AT = vec3(-24.0, 290.0, 150.0);
const vec3 CITY_AT = vec3(-190.0, 215.0, -75.0);
const vec3 SHE = vec3(216, 33, 19);     // where she stands
const vec3 HUNG = vec3(0, -178, 34);    // and where her mask hangs, once it is over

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
const int ROPE = 1, FAR = 2, SHEET = 6, LACQUER = 7, CHANGED = 8, EYE_LIT = 9;
const int LEATHER = 10, GEAR = 11, BOOT = 12, TAPE = 13, SKIN = 14, FACE = 15, HAIR = 16, MASK_EDGE = 17, LINING = 18;

#include "her.glsl"
#include "city.glsl"

/// Paper that hangs from the rope, and curls at the end.
float sheet(vec3 p) {
  float tight = layer == SLIP ? 62.0 : layer == SLIP + 1 ? 100.0 : 40.0;
  vec2 q = vec2(p.y + LONG, p.z - PAPER);
  if (q.x > 0.0) return max(abs(q.y) - 0.35, p.y - 4.0);
  vec2 k = vec2(-q.x, tight - q.y);
  float end = 56.0 / tight, turn = atan(k.x, k.y);
  return (turn < end ? abs(length(k) - tight) : length(k - tight * vec2(sin(end), cos(end)))) - 0.35;
}

/// A rope that is wound with tape, a turn every 24.
float rope(vec3 p, vec2 at, float thick) {
  return length(p.yz - at) - thick + 0.9 * abs(sin((p.x + p.y * 0.7) * PI / 24.0));
}

float lower_ropes(vec3 p) {
  return min(rope(p, vec2(-150.0, 0.0), 12.0), rope(p, vec2(-320.0, 0.0), 12.0));
}

/// How far `p` is from the edge of a shape with four corners, and less than nothing inside it.
float corners(vec2 p, vec2 at[4]) {
  float d = 1e9, side = 1.0;
  for (int i = 0, j = 3; i < 4; j = i, i++) {
    vec2 e = at[j] - at[i], w = p - at[i], b = w - e * clamp(dot(w, e) / dot(e, e), 0.0, 1.0);
    d = min(d, dot(b, b));
    bvec3 c = bvec3(p.y >= at[i].y, p.y < at[j].y, e.x * w.y > e.y * w.x);
    if (all(c) || all(not(c))) side = -side;
  }
  return side * sqrt(d);
}

// Half of it, and its eye, as in `assets/ring/icon.svg`.
const vec2 BLADE[4] = vec2[4](vec2(1.5, 18), vec2(46, 47), vec2(37, -10), vec2(1.5, -47));
const vec2 SEES[4] = vec2[4](vec2(7, -1), vec2(32, 14), vec2(29, 1), vec2(11, -10));

/// Her mask, of two blades that meet at an angle, on a tape over the rope. One of its eyes is lit.
float mask(vec3 p, inout int what) {
  vec3 q = (p - HUNG) / 3.1;
  float far = length(q) - 66.0;
  vec3 m = vec3(abs(q.x), q.yz);
  float tape = limb(p, vec3(-118, -58, 34), vec3(-26, 8, 20), 2.4, 2.4);
  tape = min(tape, limb(p, vec3(118, -58, 34), vec3(26, 8, 20), 2.4, 2.4));
  if (far > 6.0) { what = LACQUER; return min(far * 3.1, tape); }
  float deep = m.z - 9.0 + m.x * 0.42 + m.y * m.y * 0.0022;
  float eye = corners(m.xy, SEES);
  vec2 w = vec2(max(corners(m.xy, BLADE), -eye), abs(deep) * 0.86 - 1.9) + 1.0;
  float d = min(max(w.x, w.y), 0.0) + length(max(w, 0.0)) - 1.0;
  what = LACQUER;
  float lens = max(eye - 0.3, abs(deep + 1.0) * 0.86 - 0.5);
  if (q.x > 0.0 && lens < d) { d = lens; what = EYE_LIT; }
  d *= 3.1 * 0.8;
  if (tape < d) { d = tape; what = GEAR; }
  return d;
}

float map(vec3 p) {
  float best = 1e9;
  if (layer == HER) {
    int what = GEAR;
    best = her(p - SHE, what);
    thing = what;
    if (is_first) return best * 0.9;
  }
  if (layer == MASK) {
    int what = LACQUER;
    best = mask(p, what);
    thing = what;
    if (is_first) return best;
  }
  if (layer >= SLIP) {
    best = sheet(p) * 0.9;
    thing = SHEET;
    if (is_first) return best;
  }
  if (!is_first || layer == LAMPS) {
    float d = rope(p, vec2(17.0, 17.0), 16.0) * 0.95;
    if (d < best) { best = d; thing = ROPE; }
  }
  if (!is_first || layer == WALL) {
    float d = lower_ropes(p) * 0.95;
    if (d < best) { best = d; thing = ROPE; }
  }
  // It is so far away that it lights nothing here but what shines, which `around_it` sees to.
  if (is_first && layer == WALL && p.z + 40.0 < best) { best = p.z + 40.0; thing = FAR; }
  return best;
}

Material material(vec3 p, vec3 n) {
  Material m = Material(vec3(0.03), 0.0, vec2(0.02), vec3(0), vec3(0), 0.0);
  if (thing == ROPE) {
    m.color = vec3(0.012, 0.016, 0.015);
    m.rough = vec2(0.16);
    m.tilt = vec3(noise(p.xy * 0.4) - 0.5, noise(p.yz * 0.6) - 0.5, 0) * 0.05;
  } else if (thing == FAR) {
    m.light = max(city(p.xy), vec3(1e-6));
  } else if (thing == LACQUER) {
    m.color = vec3(0.010, 0.013, 0.012);
    m.rough = vec2(0.07);
  } else if (thing == EYE_LIT) {
    m.light = vec3(0.05, 1.0, 0.46) * 2.2;
  } else if (thing >= LEATHER) {
    return worn(p - SHE, n);
  } else if (thing == SHEET || thing == CHANGED) {
    m.color = thing == CHANGED ? vec3(0.008, 0.46, 0.24) : vec3(0.9);
    m.metal = -1.0;
    m.through = 0.12;
    m.tilt = vec3(noise(p.xy * 0.045) - 0.5, noise(p.yx * 0.05 + 9.0) - 0.5, 0) * 0.05;
  }
  return m;
}
