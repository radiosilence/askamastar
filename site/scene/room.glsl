// A blue wall and a white table, by a window with the sun in it, or in the evening. There are two phones, a display that is
// wired to both, and the name of the crate in solid letters.
//
// `WIDE` has the phones on the table, whose top is at 0. In a narrow window they hang on the wall, which begins at 0 and
// goes down: beside one another in `MIDDLE` and one under the other in `TALL`. `BARE` is the table with nothing on it.

const int WIDE = 1, BARE = 2, TALL = 3, MIDDLE = 4;
#define ON_THE_WALL (layer == TALL || layer == MIDDLE)
#define PAPER (ON_THE_WALL ? 34.0 : 140.0) // the glass of the phones
#define EYE (ON_THE_WALL ? vec2(-560.0, 1500.0) : vec2(330.0, 1100.0))
const float BRIGHTEST = 8.0;

uniform bool is_evening;
uniform sampler2D sign_; // how far each point is from the edge of a letter
struct Lamp { vec3 at; float size; vec3 light; float weight; };

// Its middle and half its size, as z and y. The sun that falls on the name comes through one of its panes.
const vec4 WINDOW = vec4(1232.0, 1212.0, 400.0, 585.0);
const vec3 SUN_AT = vec3(-3000.0, 2150.0, 2350.0);
#define SUN (is_evening ? vec3(0.42, 0.65, 1.0) * 11500.0 : vec3(1.0, 0.92, 0.78) * 27000.0)
const vec3 SKY_AT = vec3(-1500.0, 1300.0, 1300.0);
#define SKY (is_evening ? vec3(0.36, 0.56, 1.0) * 1.3 : vec3(0.55, 0.78, 1.0) * 3.6)

/// How much of the sun comes in at a window of six panes in the wall to the left.
float window(vec3 p) {
  if (ON_THE_WALL) p.xy += vec2(-250.0, 700.0);
  vec3 to = SUN_AT - p;
  vec2 q = (p + to * ((-1500.0 - p.x) / to.x)).zy - WINDOW.xy;
  float open = -box(q, WINDOW.zw, 4.0);
  float bars = min(abs(q.x) - 14.0, abs(nearest(q.y - WINDOW.w / 3.0, WINDOW.w * 2.0 / 3.0)) - 12.0);
  return smoothstep(-9.0, 9.0, min(open, bars));
}

Lamp chosen(vec3 p, float u) {
  if (u < 0.6) return Lamp(SUN_AT, 24.0, SUN * window(p), 1.0 / 0.6);
  return Lamp(SKY_AT, 420.0, SKY, 1.0 / 0.4);
}

/// The rest of the room, which has pale walls.
vec3 around_it(vec3 way) {
  vec3 low = vec3(0.055, 0.075, 0.095), high = vec3(0.13, 0.19, 0.25);
  vec3 light = mix(low, high, smoothstep(-0.4, 0.8, way.y - way.x * 0.5));
  return is_evening ? light * vec3(0.12, 0.17, 0.24) : light;
}

int thing;
const int WALL_ = 0, TABLE = 1, BODY = 2, GLASS = 3, SCREEN = 4, STAND = 5, CASE = 6, FACE = 7, CORD = 8, NAME = 9;
int whose; // 0 is hers and 1 his

const vec2 PHONE = vec2(158.0, 292.0);
const vec2 PHONES = vec2(150.0, 512.0); // where the middle of each is
const float FOOT = 12.0;
const vec3 DISPLAY = vec3(-478.0, 56.0, 82.0);
const vec3 DISPLAY_HALF = vec3(176.0, 56.0, 58.0);

// On the wall: half the size of each phone, the middle of each, and that of the display.
#define HUNG (layer == TALL ? vec2(179.0, 150.0) : vec2(164.0, 210.0))
#define HER (layer == TALL ? vec2(0.0, -620.0) : vec2(-182.0, -650.0))
#define HIS (layer == TALL ? vec2(0.0, -1046.0) : vec2(182.0, -650.0))
#define BETWEEN (layer == TALL ? -835.0 : -960.0)
const vec2 BETWEEN_HALF = vec2(179.0, 35.0);

#define SIGN_HALF (layer == TALL ? vec2(180.0, 43.5) : layer == MIDDLE ? vec2(262.0, 63.4) : vec2(316.0, 76.5))
#define SIGN (layer == TALL ? vec3(0.0, -120.0, 17.0) : layer == MIDDLE ? vec3(-82.0, -140.0, 20.0) : vec3(-342.0, 520.0, 26.0))
#define SIGN_DEEP (layer == TALL ? 5.5 : layer == MIDDLE ? 7.0 : 9.0)

float slab(vec3 p, vec2 half_, float round_, float deep, float soft) {
  vec2 d = vec2(box(p.xy, half_, round_) + soft, abs(p.z) - deep + soft);
  return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) - soft;
}

float curve(vec2 p, vec2 a, vec2 b, vec2 c) {
  float d = 1e9;
  vec2 last = a;
  for (int i = 1; i <= 10; i++) {
    float t = float(i) / 10.0;
    vec2 next = mix(mix(a, b, t), mix(b, c, t), t);
    d = min(d, capsule(p, last, next));
    last = next;
  }
  return d;
}

void closer(inout float d, float other, int what) { if (other < d) { d = other; thing = what; } }

void named(vec3 p, inout float d) {
  vec3 l = p - SIGN;
  float around_ = max(box(l.xy, SIGN_HALF + 4.0, 0.0), abs(l.z) - 12.0);
  if (around_ > 12.0) d = min(d, around_);
  else {
    float flat_ = texture(sign_, l.xy / (2.0 * SIGN_HALF) + 0.5).r * (SIGN_HALF.x * 2.0 / 1240.0);
    vec2 e = vec2(flat_ + 1.4, abs(l.z) - SIGN_DEEP + 1.4);
    closer(d, (length(max(e, 0.0)) + min(max(e.x, e.y), 0.0) - 1.4) * 0.9, NAME);
  }
}

float hung(vec3 p, float d) {
  named(p, d);
  for (int i = 0; i < 2; i++) {
    vec3 q = p - vec3(i == 0 ? HER : HIS, PAPER - 7.0);
    float before = d;
    closer(d, slab(q, HUNG, 26.0, 7.0, 2.6), BODY);
    closer(d, slab(q + vec3(0.0, HUNG.y + 12.0, 7.0), vec2(58.0, 16.0), 5.0, 9.0, 2.0), STAND);
    if (d < before) whose = i;
  }
  closer(d, slab(p - vec3(0.0, BETWEEN, PAPER - 16.0), BETWEEN_HALF, 12.0, 16.0, 4.0), CASE);
  closer(d, length(vec2(abs(abs(p.x) - 108.0), p.z - 6.0)) - 3.0 + max(0.0, max(p.y - BETWEEN - 90.0, BETWEEN - p.y - (layer == TALL ? 90.0 : 0.0))), CORD);
  return d;
}

float map(vec3 p) {
  float d = p.z;
  thing = WALL_;
  if (ON_THE_WALL) return hung(p, d);
  vec2 t = vec2(p.z - 150.0, p.y + 17.0);
  closer(d, box(t, vec2(152.0, 17.0), 5.0), TABLE);
  if (layer == BARE) return d;

  for (int i = 0; i < 2; i++) {
    vec3 q = p - vec3(PHONES[i], FOOT + PHONE.y, PAPER - 7.0);
    float bound = box(q.xy, PHONE + vec2(4.0, 24.0), 0.0);
    if (max(bound, abs(q.z) - 60.0) > 30.0) { d = min(d, max(bound, abs(q.z) - 60.0)); continue; }
    float before = d;
    closer(d, slab(q, PHONE, 40.0, 7.0, 2.6), BODY);
    vec3 s = p - vec3(PHONES[i], 11.0, PAPER - 12.0);
    closer(d, length(max(abs(s) - vec3(62.0, 8.0, 34.0), 0.0)) - 3.0, STAND);
    if (d < before) whose = i;
  }
  named(p, d);
  vec3 q = p - DISPLAY;
  closer(d, slab(q, DISPLAY_HALF.xy, 16.0, DISPLAY_HALF.z, 6.0), CASE);

  // From the display to each of the stands, along the table.
  if (p.y < 12.0) {
    float far = min(curve(p.xz, vec2(-302.0, 84.0), vec2(-120.0, 10.0), vec2(90.0, 112.0)),
                    curve(p.xz, vec2(-302.0, 66.0), vec2(120.0, 4.0), vec2(452.0, 108.0)));
    closer(d, length(vec2(far, p.y - 3.0)) - 3.0, CORD);
  }
  return d;
}

Material material(vec3 p, vec3 n) {
  Material m = Material(vec3(0.5), 0.0, vec2(0.05), vec3(0), vec3(0), 0.0);
  if (thing == WALL_) {
    m.color = vec3(0.052, 0.118, 0.178);
    m.metal = -1.0;
    m.tilt = vec3(noise(p.xy * 0.035) - 0.5, noise(p.yx * 0.03 + 7.0) - 0.5, 0) * 0.05;
    m.tilt.xy += (vec2(noise(p.xy * 0.4), noise(p.yx * 0.4 + 3.0)) - 0.5) * 0.05;
  } else if (thing == TABLE) {
    m.color = vec3(0.66, 0.69, 0.71);
    m.rough = vec2(0.10);
  } else if (thing == BODY) {
    float in_ = ON_THE_WALL ? -box(p.xy - (whose == 0 ? HER : HIS), HUNG, 26.0)
                            : -box(p.xy - vec2(PHONES[whose], FOOT + PHONE.y), PHONE, 40.0);
    if (n.z > 0.9 && in_ > 4.0) {
      m.color = vec3(0.004);
      m.rough = vec2(0.01);
      if (in_ > (ON_THE_WALL ? 9.0 : 11.0)) m.light = is_evening ? vec3(0.02, 0.05, 0.08) : vec3(0.92, 0.97, 1.0) * 0.95;
    } else {
      m.color = whose == 0 ? vec3(0.86, 0.87, 0.88) : vec3(0.10, 0.13, 0.17);
      m.metal = 1.0;
      m.rough = vec2(0.16);
    }
  } else if (thing == STAND) {
    m.color = vec3(0.80, 0.82, 0.83);
    m.rough = vec2(0.2);
  } else if (thing == CASE) {
    float in_ = ON_THE_WALL ? -box(p.xy - vec2(0.0, BETWEEN), BETWEEN_HALF, 12.0) : -box((p - DISPLAY).xy, DISPLAY_HALF.xy, 16.0);
    if (n.z > 0.9 && in_ > (ON_THE_WALL ? 6.0 : 9.0)) {
      m.color = vec3(0.006);
      m.rough = vec2(0.015);
    } else {
      m.color = vec3(0.82, 0.84, 0.85);
      m.rough = vec2(0.14);
    }
  } else if (thing == NAME) {
    m.color = vec3(0.90, 0.91, 0.92);
    m.rough = vec2(0.12);
  } else if (thing == CORD) {
    m.color = vec3(0.75, 0.77, 0.78);
    m.rough = vec2(0.2);
  }
  return m;
}
