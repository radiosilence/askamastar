// The pass at night: glazed tiles, a steel rail and a row of heat lamps over it. The lower edge of the rail is at 0.

const float PERIOD = 720.0;
const float PAPER = 22.0;
const vec2 EYE = vec2(-120.0, 1100.0);
const float HAZE = 0.00005;
const float BRIGHTEST = 12.0;

const int FLAT = 0, WALL = 1, LAMPS = 2, COUNTER = 3;
const int PRINTER = 4, STAR = 5;
const int UNDER = 6; // the wall with the star's shadow on it
const int SLIP = 7;  // and two more that are curled otherwise
const float LONG = 230.0; // how far down a slip begins to curl

struct Lamp { vec3 at; float size; vec3 light; float weight; };
const vec3 WARM = vec3(1.0, 0.92, 0.80) * 190.0;
const float DOME = 78.0;  // where the mouth of a lamp is
const float OUT = 170.0;  // and how far from the wall
const float LEDGE = -430.0; // the top of the counter
const float STAR_AT = -170.0;

/// One of the lamps, the nearer the likelier.
Lamp chosen(vec3 p, float u) {
  float middle = floor(p.x / PERIOD + 0.5);
  float all = 0.0, likely[5];
  for (int i = 0; i < 5; i++) {
    vec3 to = vec3((middle + float(i) - 2.0) * PERIOD, DOME + 22.0, OUT) - p;
    all += likely[i] = 1.0 / dot(to, to);
  }
  int it = 0;
  for (float left = u * all - likely[0]; left > 0.0 && it < 4; left -= likely[it]) it++;
  return Lamp(vec3((middle + float(it) - 2.0) * PERIOD, DOME + 22.0, OUT), 20.0, WARM, all / likely[it]);
}

/// The other side of the kitchen, which is only seen in what shines: more lamps, a long way behind whoever is reading.
vec3 around_it(vec3 way) {
  const vec3 DARK = vec3(0.0016, 0.0024, 0.0040);
  if (way.z < 0.05) return DARK;
  vec2 there = way.xy / way.z;
  float row = smoothstep(0.05, 0.0, abs(there.y - 0.62) - 0.07) * smoothstep(0.12, 0.0, abs(nearest(there.x, 1.1)) - 0.26);
  float low = smoothstep(0.5, 0.0, abs(there.y + 0.35)) * 0.012;
  float door = exp(-dot(there, there) * 3.0) * 0.045; // that whoever is reading stands in
  return vec3(1.0, 0.94, 0.84) * (row * 1.6 + low + door) + DARK;
}

bool is_first = false;
int thing; // that `map` came nearest to
const int TILE = 0, STEEL = 1, SHADE = 2, BULB = 3, CORD = 4, TOP = 5, SHEET = 6, CASE = 7, SPIKE = 8, CHANGED = 9;

float curve(vec2 p, vec2 a, vec2 b, vec2 c) {
  // How far `p` is from a bent line, in short straight ones.
  float d = 1e9;
  vec2 last = a;
  for (int i = 1; i <= 7; i++) {
    float t = float(i) / 7.0;
    vec2 next = mix(mix(a, b, t), mix(b, c, t), t);
    d = min(d, capsule(p, last, next));
    last = next;
  }
  return d;
}

vec2 tile_at(vec2 p, out vec2 inside) {
  float row = floor(p.y / 45.0);
  float x = p.x + mod(row, 2.0) * 45.0;
  inside = vec2(mod(x, 90.0) - 45.0, mod(p.y, 45.0) - 22.5);
  return vec2(mod(floor(x / 90.0), PERIOD / 90.0), row);
}

/// Paper that hangs from the rail, and curls at the end where it was torn off a roll.
float sheet(vec3 p) {
  float tight = layer == SLIP ? 62.0 : layer == SLIP + 1 ? 100.0 : 40.0;
  vec2 q = vec2(p.y + LONG, p.z - PAPER);
  float tooth = 3.4 * abs(nearest(p.x, 9.0)) / 4.5;
  if (q.x > 0.0) return max(abs(q.y) - 0.35, p.y - 4.0);
  vec2 k = vec2(-q.x, tight - q.y);
  float end = (54.0 + tooth) / tight, turn = atan(k.x, k.y);
  return (turn < end ? abs(length(k) - tight) : length(k - tight * vec2(sin(end), cos(end)))) - 0.35;
}

// The corners of the one that points up, clockwise, with some of it under the next.
const vec2 SLIP_OF_STAR[4] = vec2[4](vec2(0, 150), vec2(37.9, 52.2), vec2(-31.1, 5.2), vec2(-45.5, 49.7));

float cross_(vec2 a, vec2 b) { return a.x * b.y - a.y * b.x; }

/// Five slips of paper, each folded along its middle and laid over the next, on a spike. The star of `docs/logo.svg`.
float star(vec3 p, inout int what) {
  p -= vec3(0, STAR_AT, 0);
  float far = length(p - vec3(0, 0, 40.0)) - 175.0;
  if (far > 12.0) return far;
  float best = 1e9, fifth = 2.0 * PI / 5.0;
  for (int i = 0; i < 5; i++) {
    float a = float(i) * fifth, s = sin(a), c = cos(a);
    vec2 q = vec2(c * p.x - s * p.y, s * p.x + c * p.y); // with its point upwards
    float d = -1e9;
    float near = 1e9;
    for (int k = 0; k < 4; k++) {
      vec2 from = SLIP_OF_STAR[k], to = SLIP_OF_STAR[(k + 1) % 4];
      d = max(d, cross_(normalize(to - from), q - from));
      near = min(near, capsule(q, from, to));
    }
    d = d > 0.0 ? near : d;
    float along = clamp(q.y / 150.0, 0.0, 1.0);
    float high = 34.0 + (1.0 - along) * 26.0 - abs(q.x) * 0.6 + q.x * 0.14; // folded down its middle, and one side higher
    float leaf = max(d, abs(p.z - high) * 0.74 - 0.5) * 0.85;
    if (leaf < best) { best = leaf; what = i == 1 ? CHANGED : SHEET; }
  }
  float spike = max(length(p.xy) - mix(9.0, 0.4, clamp((p.z - 50.0) / 60.0, 0.0, 1.0)), p.z - 110.0) * 0.9;
  spike = min(spike, box(vec2(length(p.xy), p.z - 3.0), vec2(26.0, 3.0), 1.5));
  if (spike < best) { best = spike; what = SPIKE; }
  return best;
}

float printer(vec3 p) {
  vec3 q = p - vec3(0, LEDGE + 50.0, 135.0);
  // Its front leans back, and there is a slot in the top that the paper comes out of.
  float lean = clamp((q.y + 50.0) / 100.0, 0.0, 1.0) * 16.0;
  vec3 k = abs(vec3(q.x, q.y, q.z + lean * 0.5)) - vec3(150.0, 50.0, 70.0 - lean * 0.5) + 11.0;
  float case_ = length(max(k, 0.0)) + min(max(k.x, max(k.y, k.z)), 0.0) - 11.0;
  float slot = max(box(vec2(q.y - 50.0, q.z + 18.0), vec2(9.0, 4.0), 1.5), abs(q.x) - 128.0);
  float seam = max(abs(q.y - 22.0) - 0.9, -(case_ + 2.0));
  return max(max(case_, -slot), -seam) * 0.9;
}

float map(vec3 p) {
  float best = 1e9;
  if (layer == STAR || (layer == UNDER && !is_first)) {
    int what = SHEET;
    float d = star(p, what);
    best = d;
    thing = what;
    if (is_first) return best;
  }
  if (layer == PRINTER) {
    best = printer(p);
    thing = CASE;
    if (is_first) return best;
  }
  if (layer >= SLIP) {
    best = sheet(p) * 0.9;
    thing = SHEET;
    if (is_first) return best;
  }
  bool is_wall = !is_first || layer == WALL || layer == UNDER, is_lamp = !is_first || layer == LAMPS, is_top = !is_first || layer == COUNTER;
  if (is_wall) {
    vec2 inside;
    tile_at(p.xy, inside);
    float edge = box(inside, vec2(43.8, 21.3), 2.5);
    float high = -3.0 * smoothstep(-4.5, 0.8, edge) - 1.2 * dot(inside, inside) / 2400.0;
    float tiles = (p.z - high) * 0.6;
    if (tiles < best) { best = tiles; thing = TILE; }
  }
  if (is_lamp) {
    vec2 q = p.yz - vec2(19.0, 19.0);
    float rail = box(q, vec2(17.0, 15.0), 5.0);
    rail = max(rail, -box(p.yz - vec2(21.0, 35.0), vec2(5.5, 3.2), 1.5));
    rail = min(rail, box(p.yz - vec2(3.0, 31.0), vec2(3.0, 6.0), 2.6));
    if (rail < best) { best = rail; thing = STEEL; }

    vec3 l = vec3(nearest(p.x, PERIOD), p.y - DOME, p.z - OUT);
    vec2 k = vec2(length(l.xz), l.y);
    float outer = box(k - vec2(0.0, 45.0), vec2(66.0, 50.0), 0.0);
    if (outer > 6.0) {
      if (outer < best) { best = outer; thing = SHADE; }
    } else {
      float dome = curve(k, vec2(62.0, 0.0), vec2(57.0, 46.0), vec2(13.0, 64.0)) - 1.1;
      dome = min(dome, length(k - vec2(62.0, 0.5)) - 2.0);
      dome = min(dome, box(k - vec2(0.0, 74.0), vec2(14.0, 14.0), 2.5));
      dome = min(dome, box(k - vec2(0.0, 70.0), vec2(16.0, 2.0), 1.0));
      if (dome < best) { best = dome; thing = SHADE; }
      float bulb = length(l - vec3(0, 22, 0)) - 20.0;
      if (bulb < best) { best = bulb; thing = BULB; }
    }
    float cord = max(k.x - 3.2, 84.0 - l.y);
    if (cord < best) { best = cord; thing = CORD; }
  }
  if (is_top) {
    float top = box(p.yz - vec2(LEDGE - 14.0, 120.0), vec2(14.0, 130.0), 7.0);
    if (top < best) { best = top; thing = TOP; }
  }
  return best;
}

Material material(vec3 p, vec3 n) {
  Material m = Material(vec3(0.03), 0.0, vec2(0.02), vec3(0), vec3(0), 0.0);
  if (thing == TILE) {
    vec2 inside;
    vec2 which = tile_at(p.xy, inside);
    float edge = box(inside, vec2(43.8, 21.3), 2.5);
    if (edge > -0.4) {
      m.color = vec3(0.020, 0.023, 0.028);
      m.metal = -1.0;
    } else {
      float own = hash(which + 3.0);
      m.color = vec3(0.019, 0.024, 0.031) * (0.75 + 0.5 * own);
      // No two are set quite alike, and a glaze is never flat.
      m.tilt = vec3(hash(which + 11.0) - 0.5, hash(which + 23.0) - 0.5, 0) * 0.05;
      m.tilt.xy += (vec2(noise(p.xy * 0.11 + own * 40.0), noise(p.yx * 0.11 + own * 70.0)) - 0.5) * 0.045;
      m.rough = vec2(0.055);
    }
  } else if (thing == STEEL || thing == TOP) {
    m.color = vec3(0.56, 0.57, 0.59);
    m.metal = 1.0;
    float line = noise(vec2(nearest(p.x, PERIOD) * 0.02, (p.y + p.z) * 3.1)) - 0.5;
    m.rough = vec2(0.035, 0.17);
    m.tilt = vec3(0, line * 0.10, line * 0.06);
    if (thing == TOP) { m.color *= 0.8; m.rough = vec2(0.09, 0.22); }
  } else if (thing == SHADE) {
    vec3 l = vec3(nearest(p.x, PERIOD), p.y - DOME, p.z - OUT);
    vec2 to = normalize(l.xz + 1e-4);
    bool is_inside = dot(n.xz, to) < -0.02 || (n.y < -0.3 && l.y < 60.0 && length(l.xz) < 60.5);
    if (is_inside) {
      m.color = vec3(0.86, 0.84, 0.80);
      m.metal = -1.0;
    } else {
      m.color = vec3(0.66, 0.67, 0.69);
      m.metal = 1.0;
      m.rough = vec2(0.05, 0.05);
      m.tilt = vec3(0, 0.05 * (noise(vec2(l.y * 2.3, 1.0)) - 0.5), 0);
    }
  } else if (thing == BULB) {
    m.light = WARM;
  } else if (thing == CASE) {
    m.color = vec3(0.035, 0.035, 0.037);
    m.rough = vec2(0.16);
    m.tilt = vec3(noise(p.xy * 0.9) - 0.5, noise(p.yz * 0.9) - 0.5, 0) * 0.02;
  } else if (thing == SPIKE) {
    m.color = vec3(0.72, 0.70, 0.67);
    m.metal = 1.0;
    m.rough = vec2(0.14);
  } else if (thing == SHEET || thing == CHANGED) {
    m.color = thing == CHANGED ? vec3(0.80, 0.006, 0.020) : vec3(0.9);
    m.metal = -1.0;
    m.through = 0.12;
    m.tilt = vec3(noise(p.xy * 0.045) - 0.5, noise(p.yx * 0.05 + 9.0) - 0.5, 0) * 0.05;
  } else if (thing == CORD) {
    m.color = vec3(0.02);
  }
  return m;
}
