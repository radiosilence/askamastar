// What is behind the ring: a wet city at night, floodlights in the mist, and a crowd that is mostly screens. It is a long way
// off and out of focus, so it is painted and not built. The middle is where the ring is, and it repeats every `CITY_WIDE`.

const float CITY_WIDE = 1440.0;
const vec3 SODIUM = vec3(1.0, 0.56, 0.16), MOON = vec3(0.80, 0.95, 0.84);
/// The bank of floodlights that she has behind her.
const vec2 FLOOD = vec2(478.0, 292.0);

/// A block of light with soft edges, from 1 inside to 0.
float pane(vec2 p, vec2 half_, float soft) {
  vec2 d = smoothstep(soft, -soft, abs(p) - half_);
  return d.x * d.y;
}

/// A street of buildings: how high each is, and in which windows somebody is up.
vec3 street(vec2 p, float wide, float low, float high, float seed, float soft, out float covers) {
  float which = mod(floor(p.x / wide), CITY_WIDE / wide);
  float top = mix(low, high, hash(vec2(which, seed)));
  float across = mod(p.x, wide) - wide * 0.5;
  covers = smoothstep(soft, -soft, p.y - top) * smoothstep(soft, -soft, abs(across) - wide * 0.5 + soft);
  vec2 every = vec2(11.0, 15.0) * (wide / 90.0);
  vec2 window = floor(vec2(across, p.y) / every);
  vec2 inside = (fract(vec2(across, p.y) / every) - 0.5) * every;
  float one = hash(window + vec2(which * 17.0, seed));
  float is_lit = step(0.84, one) * step(p.y, top - every.y) * step(abs(across), wide * 0.5 - every.x * 0.6);
  vec3 tint = one > 0.93 ? MOON * 0.6 : SODIUM;
  return tint * is_lit * pane(inside, every * vec2(0.26, 0.30), soft) * (0.25 + 0.75 * hash(window + which));
}

/// A tall sign on a wall. It says nothing, in bars.
vec3 sign_(vec2 p, vec2 at, vec2 half_, vec3 tint, float seed) {
  vec2 q = p - at;
  q.x = nearest(q.x, CITY_WIDE);
  float row = floor((q.y + half_.y) / 13.0);
  float bar = pane(vec2(q.x, nearest(q.y + half_.y - 6.5, 13.0)), vec2(half_.x * (0.35 + 0.65 * hash(vec2(row, seed))), 3.4), 2.2);
  float frame = pane(q, half_ + 5.0, 2.0) - pane(q, half_ + 2.5, 2.0);
  float is_on = step(abs(q.y), half_.y);
  float glow = exp(-length(max(abs(q) - half_, 0.0)) / 34.0) * 0.10;
  return tint * (bar * is_on * 1.1 + frame * 0.5 + glow);
}

/// People as far as can be seen, each with a screen held up.
vec3 crowd(vec2 p, inout vec3 behind) {
  vec3 sum = vec3(0);
  for (int i = 0; i < 6; i++) {
    float near = float(i) / 5.0;
    float wide = mix(20.0, 60.0, near), line = mix(78.0, -150.0, near), soft = mix(1.2, 3.4, near);
    wide = CITY_WIDE / floor(CITY_WIDE / wide);
    float x = p.x + near * 31.0 + float(i) * 7.0;
    float which = mod(floor(x / wide), CITY_WIDE / wide);
    vec2 own = vec2(hash(vec2(which, float(i) + 3.0)), hash(vec2(which, float(i) + 41.0)));
    vec2 q = vec2(mod(x, wide) - wide * 0.5 - (own.x - 0.5) * wide * 0.3, p.y - line - (own.y - 0.5) * wide * 0.7);
    // Heads and shoulders, black against whatever is behind.
    float head = length(q * vec2(1.0, 0.86)) - wide * 0.21;
    float body = length(vec2(q.x, max(q.y + wide * 0.66, 0.0))) - wide * 0.47;
    float covers = smoothstep(soft, -soft, min(head, body));
    behind *= 1.0 - covers;
    sum *= 1.0 - covers;
    if (own.x + own.y * 0.3 > 0.45) {
      float a = (own.y - 0.5) * 0.7;
      vec2 k = q - vec2((own.y - 0.5) * wide * 0.5, wide * (0.42 + own.x * 0.35));
      k = vec2(cos(a) * k.x + sin(a) * k.y, cos(a) * k.y - sin(a) * k.x);
      if (own.y > 0.66) k = k.yx;
      vec3 tint = own.x > 0.80 ? SODIUM : own.y > 0.3 ? MOON : MOON * vec3(0.55, 0.85, 0.72);
      float screen = pane(k, vec2(0.115, 0.20) * wide, soft * 0.6);
      sum = mix(sum, tint * mix(0.42, 0.85, own.y) * (0.75 + 0.5 * k.y / wide), screen);
      sum += tint * 0.05 * exp(-length(k) / (wide * 0.35));
    }
  }
  return sum;
}

vec3 city(vec2 p) {
  vec2 to = p - FLOOD;
  to.x = nearest(to.x, CITY_WIDE);
  float far = length(to);

  // The mist is lit from where the floodlights are, and thins out towards the left.
  vec3 all = vec3(0.0010, 0.0032, 0.0024) + vec3(0.004, 0.012, 0.008) * smoothstep(420.0, 60.0, p.y);
  float covers;
  vec3 windows = street(p + vec2(20, 0), 80.0, 190.0, 400.0, 5.0, 3.4, covers);
  all = mix(all, vec3(0.0010, 0.0026, 0.0020) + windows * 0.30, covers);
  windows = street(p, 144.0, 120.0, 330.0, 9.0, 3.0, covers);
  all = mix(all, vec3(0.0006, 0.0014, 0.0011) + windows * 0.42, covers);
  all += sign_(p, vec2(-586, 214), vec2(15, 78), SODIUM, 3.0) * 0.55;
  all += sign_(p, vec2(40, 262), vec2(11, 62), MOON * vec3(0.6, 0.9, 0.75), 8.0) * 0.26;
  all += sign_(p, vec2(640, 170), vec2(19, 60), SODIUM, 13.0) * 0.50;

  vec3 mist = vec3(0.10, 0.42, 0.26) * (exp(-far / 170.0) * 0.34 + exp(-length((p - vec2(300, 90)) * vec2(1.0, 1.3)) / 150.0) * 0.16) + vec3(0.55, 0.80, 0.62) * exp(-far / 48.0) * 0.30;
  mist *= 0.75 + 0.5 * noise(p * vec2(0.011, 0.02) + 3.0);
  all = mix(all, all * 0.6, 0.3) + mist;

  // Two rows of lamps on a frame.
  vec2 cell = vec2(nearest(to.x, 27.0), nearest(to.y + 13.5, 27.0));
  bool is_lamp = abs(to.x) < 67.0 && abs(to.y) < 27.0;
  float lamp = is_lamp ? smoothstep(2.4, -2.4, length(cell) - 9.0) : 0.0;
  float frame = pane(to, vec2(71.0, 31.0), 1.2);
  all = mix(all, vec3(0.004), frame);
  all += vec3(0.88, 1.0, 0.90) * lamp * 5.0;
  if (is_lamp) all += vec3(0.4, 0.8, 0.55) * exp(-length(cell) / 7.0) * 0.5;

  // Rain, where there is light to see it by.
  vec2 r = vec2(p.x + p.y * 0.16, p.y);
  float drop = hash(vec2(mod(floor(r.x / 3.0), CITY_WIDE / 3.0), floor((r.y + 900.0 * hash(vec2(floor(r.x / 3.0), 1.0))) / 46.0)));
  float streak = step(0.93, drop) * smoothstep(1.5, 0.2, abs(mod(r.x, 3.0) - 1.5));
  all += vec3(0.6, 0.9, 0.72) * streak * (0.10 * exp(-far / 190.0) + 0.004);

  vec3 people = crowd(p, all);
  return all + people * smoothstep(-330.0, -40.0, p.y);
}
