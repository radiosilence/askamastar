// Her, on the top rope: masked, in a long coat that the wind has, with her wrists taped. She is about to leave it. What
// she stands on is at 0 here, and she faces left.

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

const vec3 HEAD = vec3(-70, 190, 4);
const vec3 JADE = vec3(0.008, 0.46, 0.24);
const vec3 OWN = vec3(0.24, 0.15, 0.11);

/// Where `p` is on her head, whose face is towards positive `z`. She looks past whoever is reading.
vec3 on_face(vec3 p) {
  p -= HEAD;
  const float a = -0.72, b = 0.24;
  p = vec3(cos(a) * p.x + sin(a) * -p.z, p.y, sin(a) * p.x + cos(a) * p.z);
  return vec3(p.x, cos(b) * p.y - sin(b) * p.z, sin(b) * p.y + cos(b) * p.z);
}

/// One side of the coat, which is held at her shoulders and fans out from there. It ends in tails.
float coat(vec3 p, float side) {
  vec2 q = p.xy - vec2(-34.0, 158.0);
  float r = length(q), turn = atan(q.y, q.x);
  float from = side > 0.0 ? -0.72 : -0.88, to = side > 0.0 ? -0.10 : 0.13;
  float part = (turn - from) / (to - from);
  float tail = abs(fract(part * (side > 0.0 ? 2.0 : 3.0) + 0.15) - 0.5);
  float end = (side > 0.0 ? 205.0 : 238.0) + 40.0 * part - 62.0 * tail;
  float edge = max(max(turn - to, from - turn) * r, max(r - end, 6.0 - r));
  float loose = clamp(r / 230.0, 0.0, 1.0);
  float fold = 17.0 * sin(turn * 13.0 + side * 1.4 + r * 0.012) + 7.0 * sin(turn * 29.0 - r * 0.017);
  float at = side * mix(24.0, 13.0, loose) + fold * loose * loose * 1.1;
  return max(edge * 0.8, abs(p.z - at) * 0.6 - 0.7) * 0.8;
}

void nearer(inout float best, inout int what, float d, int is) {
  if (d < best) { best = d; what = is; }
}

// Slips that went up as she landed: where each is, how it is turned and how much it is bent.
const int SLIPS = 9;
const vec3 THROWN[SLIPS] = vec3[SLIPS](vec3(-168, 128, 10), vec3(-142, 226, -30), vec3(-186, 40, 44), vec3(-24, 262, 20), vec3(64, 268, -40), vec3(150, 232, 30), vec3(208, 176, -20), vec3(-226, 196, 0), vec3(226, 66, 40));
const vec3 TURNED[SLIPS] = vec3[SLIPS](vec3(0.5, 0.7, 0.011), vec3(-0.5, -0.8, -0.014), vec3(1.1, 0.5, 0.012), vec3(1.3, -0.6, 0.016), vec3(-1.0, 0.9, -0.010), vec3(0.8, 0.6, 0.014), vec3(-0.3, -0.7, 0.012), vec3(-1.2, 0.9, 0.013), vec3(0.4, 0.9, -0.013));

float slips(vec3 p, inout int what) {
  float best = 1e9;
  for (int i = 0; i < SLIPS; i++) {
    vec3 q = p - THROWN[i];
    float far = length(q) - 34.0;
    if (far > 8.0) { best = min(best, far); continue; }
    float a = TURNED[i].x, b = TURNED[i].y;
    q.xy = vec2(cos(a) * q.x + sin(a) * q.y, cos(a) * q.y - sin(a) * q.x);
    q.yz = vec2(cos(b) * q.y + sin(b) * q.z, cos(b) * q.z - sin(b) * q.y);
    float high = TURNED[i].z * (q.y * q.y - 200.0);
    float d = max(max(abs(q.y) - 25.0, abs(q.x) - 10.5), abs(q.z - high) * 0.72 - 0.35) * 0.85;
    if (d < best) { best = d; what = i == 0 ? CHANGED : SHEET; }
  }
  return best;
}

#include "head.glsl"

// Her bones, which her boots are measured from: the leg that she stands on, and the one that is behind it.
const vec3 KNEE[2] = vec3[2](vec3(-82, 84, -20), vec3(-42, 54, 27));
const vec3 ANKLE[2] = vec3[2](vec3(-54, 21, -14), vec3(31, 35, 19));
const vec3 HEEL[2] = vec3[2](vec3(-47, 7.5, -14), vec3(39, 28, 18));
const vec3 BALL[2] = vec3[2](vec3(-72, 6.5, -12.5), vec3(16, 9, 14.5));
const vec3 TOE[2] = vec3[2](vec3(-83, 5.0, -12), vec3(6, 4.5, 14));

/// One of her boots, laced to under the knee, with a pad over that.
void boot(vec3 p, int i, inout float best, inout int what) {
  vec3 down = normalize(ANKLE[i] - KNEE[i]), ahead = normalize(cross(cross(down, BALL[i] - HEEL[i]), down));
  vec3 top = mix(KNEE[i], ANKLE[i], 0.16), calf = mix(KNEE[i], ANKLE[i], 0.40);
  float shaft = blend(limb(p, top, ANKLE[i], 10.6, 6.6), limb(p, top - ahead * 2.0, calf - ahead * 4.0, 9.4, 8.4), 5.0);
  float foot = blend(limb(p, ANKLE[i], HEEL[i], 6.8, 6.0), limb(p, HEEL[i], BALL[i], 5.8, 6.2), 4.0);
  foot = blend(foot, limb(p, ANKLE[i] + ahead * 3.0, BALL[i], 6.0, 5.8), 5.0);
  foot = blend(foot, limb(p, BALL[i], TOE[i], 6.2, 4.6), 3.0);
  float it = max(blend(shaft, foot, 4.0), -p.y - 0.5);
  nearer(best, what, it, BOOT);
  nearer(best, what, max(it - 0.9, abs(dot(p - top, down)) - 1.7), LINING);
  if (i == 0) nearer(best, what, max(it - 0.8, abs(p.y - 0.9) - 1.3), LINING);
  vec3 pad = p - KNEE[i] - ahead * 1.0;
  nearer(best, what, blend(egg(pad, vec3(11.6)), egg(pad - ahead * 3.5, vec3(8.4)), 3.0), BOOT);
}

/// The hand that holds the rope, whose fingers go around it.
void grip(vec3 p, inout float best, inout int what) {
  const vec2 ROPE_AT = vec2(-16.0, -2.0);
  const float LAST[4] = float[4](1.22, 1.44, 1.50, 1.38);
  nearer(best, what, blend(egg(p - vec3(-110, 5.0, -3), vec3(9.6, 4.6, 8.0)), limb(p, vec3(-110, 15, -11), vec3(-110, 8, -7), 5.4, 5.2), 4.0), TAPE);
  float far = length(p - vec3(-110, 0, 8)) - 24.0;
  if (far > 10.0) { nearer(best, what, far, SKIN); return; }
  float fingers = 1e9;
  for (int i = 0; i < 4; i++) {
    float x = -117.2 + 4.75 * float(i), around_ = 0.26;
    vec3 joint = vec3(x, ROPE_AT + 19.2 * vec2(cos(around_), sin(around_)));
    for (int j = 1; j <= 3; j++) {
      around_ = mix(0.26, LAST[i], float(j) / 3.0);
      vec3 next = vec3(x + 0.3 * float(j), ROPE_AT + 18.6 * vec2(cos(around_), sin(around_)));
      fingers = min(fingers, limb(p, joint, next, 2.75 - 0.2 * float(j), 2.6 - 0.2 * float(j)));
      joint = next;
    }
  }
  float thumb = blend(limb(p, vec3(-103, 5, -4), vec3(-98.5, 3.0, 2), 3.2, 2.7), limb(p, vec3(-98.5, 3.0, 2), vec3(-97.5, -0.5, 8.5), 2.7, 2.1), 1.5);
  nearer(best, what, min(fingers, thumb), SKIN);
}

/// The one that is out behind her, open.
void spread(vec3 p, inout float best, inout int what) {
  const vec3 WRIST = vec3(93, 190, 47);
  const vec2 OUT = vec2(0.90, 0.436);
  vec3 q = p - WRIST;
  if (length(q) > 60.0) { nearer(best, what, length(q) - 45.0, SKIN); return; }
  q = vec3(dot(q.xy, OUT), dot(q.xy, vec2(-OUT.y, OUT.x)), q.z);
  nearer(best, what, blend(limb(q, vec3(-3, 0, 0), vec3(4, 0, 0), 5.2, 5.0), min(limb(q, vec3(4, 1.5, 0), vec3(13, 3.6, 0), 4.6, 3.9), limb(q, vec3(4, -1.5, 0), vec3(12.5, -4.2, 0), 4.6, 3.7)), 4.0), TAPE);
  float fingers = blend(limb(q, vec3(4, 4, 1), vec3(9, 11, 3), 3.4, 2.9), limb(q, vec3(9, 11, 3), vec3(14.5, 15, 3.5), 2.8, 2.2), 1.5);
  for (int i = 0; i < 4; i++) {
    float turn = 0.40 - 0.26 * float(i), much = i == 3 ? 4.4 : i == 0 ? 5.2 : 5.8;
    vec3 way = vec3(cos(turn), sin(turn), 0.0), joint = vec3(14.5, 5.0 - 3.5 * float(i), 0);
    for (int j = 1; j <= 3; j++) {
      vec3 next = joint + much * normalize(way + vec3(0.03, -0.05, 0.20) * float(j));
      fingers = min(fingers, limb(q, joint, next, 3.1 - 0.25 * float(j), 2.8 - 0.25 * float(j)));
      joint = next;
    }
  }
  nearer(best, what, fingers, SKIN);
}

float her(vec3 p, inout int what) {
  int paper = SHEET;
  float best = slips(p, paper);
  what = paper;
  float far = length(p - vec3(50, 118, 0)) - 232.0;
  if (far > 15.0) return min(best, far);

  // Her body, in what she fights in.
  float body = egg(p - vec3(4, 75, 0), vec3(18, 16, 19));
  body = blend(body, limb(p, vec3(0, 84, 0), vec3(-20, 114, 0), 15.0, 14.0), 14.0);
  body = blend(body, egg(p - vec3(-36, 138, 0), vec3(17, 25, 24)), 14.0);
  body = blend(body, limb(p, vec3(-46, 156, 0), vec3(-62, 176, 2), 9.5, 7.5), 9.0);
  float front = blend(limb(p, vec3(0, 73, -11), KNEE[0], 15.5, 9.5), limb(p, vec3(-16, 82, -13), vec3(-54, 88, -17), 13.5, 11.5), 6.0);
  float back = blend(limb(p, vec3(8, 72, 12), KNEE[1], 16.0, 9.5), limb(p, vec3(-4, 73, 15), vec3(-26, 65, 22), 14.0, 12.0), 6.0);
  body = blend(blend(body, front, 9.0), back, 9.0);
  for (int i = 0; i < 2; i++) boot(p, i, best, what);

  // The arm that holds the rope, and the one that is out behind her for balance.
  float sleeve = blend(limb(p, vec3(-44, 152, -20), vec3(-98, 108, -34), 12.5, 8.6), limb(p, vec3(-98, 108, -34), vec3(-112, 58, -26), 8.8, 9.6), 5.0);
  sleeve = min(sleeve, blend(limb(p, vec3(-36, 154, 18), vec3(18, 150, 50), 13.0, 9.0), limb(p, vec3(18, 150, 50), vec3(64, 176, 50), 9.2, 10.2), 5.0));
  sleeve = blend(sleeve, limb(p, vec3(-50, 162, 2), vec3(-26, 153, 24), 9.5, 12.5), 8.0);
  // It is creased where they bend.
  float bent = min(length(p - vec3(-98, 108, -34)), length(p - vec3(18, 150, 50)));
  sleeve += 0.8 * smoothstep(26.0, 6.0, bent) * sin(dot(p, vec3(0.75, 0.55, 0.3)));
  float cuffs = min(max(limb(p, vec3(-98, 108, -34), vec3(-112, 58, -26), 9.6, 10.4), abs(dot(p - vec3(-111.6, 54, -25.6), normalize(vec3(-14, -50, 8)))) - 1.7),
    max(limb(p, vec3(18, 150, 50), vec3(64, 176, 50), 10.0, 11.0), abs(dot(p - vec3(65, 176.5, 50), normalize(vec3(46, 26, 0)))) - 1.7));
  nearer(best, what, body, GEAR);
  nearer(best, what, cuffs, LINING);

  // The collar stands up behind her neck.
  vec3 neck = p - vec3(-50, 164, 1);
  float collar = max(abs(length(neck.xz * vec2(1.0, 0.9)) - 17.0 - neck.y * 0.24) - 0.9, max(neck.y - 21.0 - neck.x * 0.7, -6.0 - neck.y));
  nearer(best, what, collar * 0.75, LEATHER);
  // On her back it is as close as a second skin, and from there the wind has it.
  float close = max(body - 2.5, max(-dot(p - vec3(-24, 112, 0), normalize(vec3(1.0, 0.5, 0.0))), 88.0 - p.y));
  nearer(best, what, min(blend(close, sleeve, 8.0), coat(p, 1.0)), LEATHER);
  nearer(best, what, coat(p, -1.0), LINING);

  nearer(best, what, min(limb(p, vec3(-111, 60, -26), vec3(-110, 15, -11), 7.0, 5.5), limb(p, vec3(62, 175, 50), vec3(95, 191, 47), 7.2, 5.5)), TAPE);
  grip(p, best, what);
  spread(p, best, what);
  her_head(p, best, what);
  return best;
}

/// Where the laces of her boots are, from 0 to 1: up the front of each, and a little to this side of it.
float laces(vec3 p) {
  int i = length(p - ANKLE[0]) < length(p - ANKLE[1]) ? 0 : 1;
  vec3 down = normalize(ANKLE[i] - KNEE[i]), ahead = normalize(cross(cross(down, BALL[i] - HEEL[i]), down));
  ahead = normalize(ahead + 0.9 * normalize(cross(down, ahead) * sign(cross(down, ahead).z)));
  vec3 w = p - KNEE[i];
  float along = dot(w, down), most = length(ANKLE[i] - KNEE[i]) + (i == 0 ? 4.0 : -4.0);
  w -= down * along;
  if (along < 13.0 || along > most || dot(normalize(w), ahead) < 0.80) return 0.0;
  float across = dot(w, cross(down, ahead));
  float line = min(abs(nearest(along + across * 0.7, 7.5)), abs(nearest(along - across * 0.7, 7.5)));
  return smoothstep(0.95, 0.65, line);
}

/// What she wears, at `p` with its surface turned to `n`.
Material worn(vec3 p, vec3 n) {
  Material m = Material(vec3(0.012), 0.0, vec2(0.2), vec3(0), vec3(0), 0.0);
  if (thing == LEATHER) {
    m.color = vec3(0.003, 0.004, 0.004);
    m.rough = vec2(0.17);
  } else if (thing == LINING) {
    m.color = JADE * 0.55;
    m.rough = vec2(0.24);
  } else if (thing == GEAR) {
    // It takes no light, so that what is seen of her is her outline.
    m.color = vec3(0.0025, 0.0035, 0.0032);
    m.metal = -1.0;
  } else if (thing == BOOT) {
    m.color = mix(vec3(0.003), vec3(0.62, 0.60, 0.54), laces(p));
    m.rough = vec2(0.30);
  } else if (thing == TAPE) {
    m.color = vec3(0.74, 0.72, 0.66) * (0.70 + 0.30 * smoothstep(0.0, 0.5, abs(nearest(p.y * 0.9 + p.x * 0.5, 5.0)) - 0.25));
    m.metal = -1.0;
  } else if (thing == SKIN) {
    m.color = OWN;
    m.rough = vec2(0.35);
  } else if (thing == HAIR) {
    m.color = vec3(0.008);
    m.rough = vec2(0.20);
  } else if (thing == MASK_EDGE) {
    m.color = vec3(0.80, 0.78, 0.72);
    m.rough = vec2(0.12);
  } else if (thing == FACE) {
    face(p, m);
  }
  return m;
}
