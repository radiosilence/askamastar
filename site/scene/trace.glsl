// Follows light through a scene, from the eye back to the lamps. A scene is a file of its own, which says how far a point
// is from anything (`map`), what a thing is made of (`material`) and where its lamps are.
//
// One unit is one CSS pixel. `x` is to the right, `y` up and `z` towards the reader, and the paper hangs at `PAPER`.
// Nothing gets smaller with distance from left to right, so a scene that repeats every `PERIOD` can be laid side by side
// at any width. From top to bottom it does, as seen by an eye at `EYE`.

const float PI = 3.14159265;

uniform vec4 view;      // left, top, width and height
uniform float density;  // dots to a pixel
uniform int nth;        // of the passes over it
uniform int layer;
uniform bool is_plan;  // what is there and how it is turned, without its light

out vec4 color;

uvec4 state;

vec4 dice() {
  state = state * 1664525u + 1013904223u;
  state += state.yzxy * state.wxyz;
  state ^= state >> 16u;
  state += state.yzxy * state.wxyz;
  return vec4(state) / 4294967296.0;
}

float hash(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}

float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + 1.0), f.x), f.y);
}

float box(vec2 p, vec2 half_, float round_) {
  vec2 q = abs(p) - half_ + round_;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - round_;
}

float capsule(vec2 p, vec2 a, vec2 b) {
  vec2 pa = p - a, ba = b - a;
  return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0));
}

/// From `x`, the middle of the nearest of those that repeat.
float nearest(float x, float every) { return mod(x + every * 0.5, every) - every * 0.5; }

struct Material {
  vec3 color;
  float metal;      // or a glaze over the colour, at 0
  vec2 rough;       // along `x`, and across it
  vec3 tilt;        // of its surface, from what its shape says
  vec3 light;       // that it gives
  float through;    // how much of it comes out at the back
};

// What a scene gives.
SCENE

vec3 normal(vec3 p) {
  const vec2 e = vec2(0.04, -0.04);
  return normalize(e.xyy * map(p + e.xyy) + e.yyx * map(p + e.yyx) + e.yxy * map(p + e.yxy) + e.xxx * map(p + e.xxx));
}

/// How far it is to the first thing from `from`, or less than nothing.
float march(vec3 from, vec3 to, float most) {
  float t = 0.0;
  for (int i = 0; i < 200; i++) {
    float d = map(from + to * t);
    if (d < 0.015) return t;
    t += d;
    if (t > most) return -1.0;
  }
  return -1.0;
}

bool reaches(vec3 from, vec3 to, float far) {
  float t = 0.0;
  for (int i = 0; i < 90; i++) {
    float d = map(from + to * t);
    if (d < 0.01) return false;
    t += d;
    if (t > far) return true;
  }
  return true;
}

mat3 around(vec3 n) {
  vec3 a = normalize(cross(abs(n.y) < 0.9 ? vec3(0, 1, 0) : vec3(1, 0, 0), n));
  return mat3(a, cross(n, a), n);
}

vec3 scattered(vec3 n) {
  vec4 u = dice();
  float r = sqrt(u.x), a = 2.0 * PI * u.y;
  return around(n) * vec3(r * cos(a), r * sin(a), sqrt(1.0 - u.x));
}

/// What one lamp, chosen by chance, gives a surface at `p`; without a normal, a speck of dust there.
vec3 lit(vec3 p, vec3 n, bool is_dust) {
  vec4 u = dice();
  Lamp lamp = chosen(p, u.z);
  vec3 to = lamp.at - p;
  float far = length(to);
  float least = sqrt(max(0.0, 1.0 - lamp.size * lamp.size / (far * far)));
  float c = mix(least, 1.0, u.x), s = sqrt(1.0 - c * c), a = 2.0 * PI * u.y;
  vec3 way = around(to / far) * vec3(s * cos(a), s * sin(a), c);
  float faces = is_dust ? 0.25 : max(0.0, dot(n, way)) / PI;
  if (faces <= 0.0) return vec3(0);
  if (!reaches(p + n * 0.08, way, far - lamp.size - 0.5)) return vec3(0);
  return lamp.light * faces * 2.0 * PI * (1.0 - least) * lamp.weight;
}

/// What comes to `from` along `way`, and whether anything is there. What the eye sees first may be left out of a layer,
/// though it still gives its light and throws its shadow.
vec3 follow(vec3 from, vec3 way, bool is_eye, out float alpha) {
  vec3 sum = vec3(0), left = vec3(1);
  bool sees_lamps = is_eye;
  alpha = 0.0;
  is_first = is_eye;
  for (int bounce = 0; bounce < 7; bounce++) {
    float t = march(from, way, 4000.0);
    if (is_first) {
      is_first = false;
      float air = t < 0.0 ? 1500.0 : t;
      // Dust in the last stretch before what is seen, where the lamps are.
      float deep = min(air, 420.0), at_ = air - deep * dice().x;
      if (HAZE > 0.0) sum += HAZE * deep * lit(from + way * at_, vec3(0), true);
      if (t < 0.0) return sum;
      alpha = 1.0;
    }
    if (t < 0.0) { sum += left * around_it(way); break; }
    vec3 p = from + way * t, n = normal(p);
    if (dot(n, way) > 0.0) n = -n;
    Material m = material(p, n);
    if (sees_lamps) sum += min(left * m.light, bounce == 0 ? vec3(1e3) : vec3(BRIGHTEST));
    if (dot(m.light, vec3(1)) > 0.0) break;
    n = normalize(n + m.tilt);
    vec4 u = dice();
    // A surface of many small ones, each turned a little; a brushed one is turned across the brushing.
    float r = sqrt(-2.0 * log(max(u.x, 1e-6)));
    vec3 along = normalize(vec3(1, 0, 0) - n * n.x + vec3(0, 1e-4, 0)), across = cross(n, along);
    vec3 facet = normalize(n + along * r * cos(2.0 * PI * u.y) * m.rough.x + across * r * sin(2.0 * PI * u.y) * m.rough.y);
    vec3 mirrored = reflect(way, facet);
    float graze = pow(1.0 - clamp(dot(-way, facet), 0.0, 1.0), 5.0);
    if (m.metal > 0.5) {
      left *= mix(m.color, vec3(1), graze);
      if (dot(mirrored, n) <= 0.0) mirrored = reflect(mirrored, n);
      way = mirrored;
      sees_lamps = true;
    } else {
      float glaze = m.metal < 0.0 ? 0.0 : mix(0.045, 1.0, graze);
      if (u.z < glaze) {
        way = dot(mirrored, n) > 0.0 ? mirrored : reflect(mirrored, n);
        sees_lamps = true;
      } else {
        bool is_through = dice().x < m.through;
        vec3 side = is_through ? -n : n;
        left *= m.color;
        sum += left * lit(p + (is_through ? -n * 1.4 : vec3(0)), side, false);
        way = scattered(side);
        if (is_through) p -= n * 1.4;
        n = side;
        sees_lamps = false;
      }
    }
    from = p + n * 0.08;
    float most = max(left.r, max(left.g, left.b));
    if (bounce > 2) { if (dice().x > most) break; left /= most; }
  }
  return sum;
}

void main() {
  ivec2 dot_ = ivec2(gl_FragCoord.xy);
  state = uvec4(dot_, nth, 7919 * layer + 13);
  dice();
  vec2 at_ = (vec2(dot_) + dice().xy) / density;
  vec3 seen = vec3(view.x + at_.x, view.y - at_.y, PAPER);
  vec3 eye = vec3(seen.x, EYE.x, PAPER + EYE.y);
  float alpha;
  if (is_plan) {
    is_first = true;
    vec3 way = normalize(seen - eye);
    float t = march(eye, way, 4000.0);
    is_first = false;
    vec3 p = eye + way * max(t, 0.0), n = normal(p);
    Material m = material(p, n);
    color = t < 0.0 ? vec4(0) : vec4(n.xy, m.color.g * 6.0 + m.metal * 0.5 + p.z * 0.01, 1);
  } else if (layer == FLAT) {
    // White paper that hangs everywhere, for the light that falls on it.
    vec3 n = vec3(0, 0, 1);
    color = vec4(0.9 * lit(seen, n, false), 1);
    vec3 way = scattered(n);
    color.rgb += 0.9 * follow(seen + n * 0.1, way, false, alpha);
  } else {
    color = vec4(follow(eye, normalize(seen - eye), true, alpha), 0);
    color.a = alpha;
  }
}
