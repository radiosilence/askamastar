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

float her(vec3 p, inout int what) {
  int paper = SHEET;
  float best = slips(p, paper);
  what = paper;
  float far = length(p - vec3(50, 118, 0)) - 205.0;
  if (far > 15.0) return min(best, far);

  // Her body, in what she fights in.
  float body = egg(p - vec3(6, 74, 0), vec3(20, 17, 20));
  body = blend(body, limb(p, vec3(2, 84, 0), vec3(-20, 114, 0), 15.5, 14.0), 14.0);
  body = blend(body, egg(p - vec3(-36, 138, 0), vec3(17, 25, 24)), 14.0);
  body = blend(body, limb(p, vec3(-46, 156, 0), vec3(-62, 176, 2), 9.5, 7.5), 9.0);
  float front = blend(limb(p, vec3(0, 73, -11), vec3(-84, 88, -20), 16.5, 10.5), limb(p, vec3(-84, 88, -20), vec3(-52, 22, -15), 10.0, 7.0), 6.0);
  float back = blend(limb(p, vec3(10, 72, 12), vec3(-44, 55, 27), 17.0, 11.0), limb(p, vec3(-44, 55, 27), vec3(32, 34, 19), 10.5, 6.5), 6.0);
  nearer(best, what, blend(blend(body, front, 9.0), back, 9.0), GEAR);

  // Boots to under the knee, which stand on the rope.
  float boot = limb(p, vec3(-80, 76, -19.5), vec3(-53, 18, -14), 12.2, 8.2);
  boot = blend(boot, limb(p, vec3(-52, 10, -14), vec3(-78, 5.5, -12), 7.8, 5.5), 6.0);
  float other = limb(p, vec3(-32, 52, 26), vec3(33, 33, 18), 12.6, 7.4);
  other = blend(other, limb(p, vec3(38, 29, 17), vec3(10, 4.5, 14), 7.0, 5.0), 5.0);
  boot = min(boot, other);
  nearer(best, what, max(boot, -p.y - 1.0), BOOT);
  // A band at the top of each.
  vec3 k = p - vec3(-77.5, 70.0, -19.2);
  float band = max(limb(p, vec3(-80, 76, -19.5), vec3(-53, 18, -14), 13.2, 9.2), abs(dot(k, normalize(vec3(-27, 58, -5.5)))) - 1.8);
  k = p - vec3(-23.0, 49.0, 25.0);
  band = min(band, max(limb(p, vec3(-32, 52, 26), vec3(33, 33, 18), 13.6, 8.4), abs(dot(k, normalize(vec3(-65, 19, 8)))) - 1.8));
  nearer(best, what, band, LINING);

  // The arm that holds the rope, and the one that is out behind her for balance.
  float sleeve = blend(limb(p, vec3(-46, 152, -22), vec3(-98, 108, -34), 11.5, 9.0), limb(p, vec3(-98, 108, -34), vec3(-112, 58, -26), 9.0, 9.5), 6.0);
  sleeve = min(sleeve, blend(limb(p, vec3(-36, 154, 24), vec3(18, 150, 50), 12.0, 9.5), limb(p, vec3(18, 150, 50), vec3(64, 176, 50), 9.5, 10.0), 6.0));
  // The collar stands up behind her neck.
  vec3 neck = p - vec3(-50, 164, 1);
  float collar = max(abs(length(neck.xz * vec2(1.0, 0.9)) - 17.0 - neck.y * 0.24) - 0.9, max(neck.y - 21.0 - neck.x * 0.7, -6.0 - neck.y));
  sleeve = min(sleeve, collar * 0.75);
  nearer(best, what, sleeve, GEAR);
  // On her back it is as close as a second skin, and from there the wind has it.
  float worn = max(body - 3.0, -dot(p - vec3(-24, 112, 0), normalize(vec3(1.0, 0.5, 0.0))));
  nearer(best, what, min(worn, coat(p, 1.0)), LEATHER);
  nearer(best, what, coat(p, -1.0), LINING);

  float tape = min(limb(p, vec3(-111, 60, -26), vec3(-110, 17, -13), 7.0, 5.6), limb(p, vec3(62, 175, 50), vec3(93, 190, 47), 7.2, 5.8));
  nearer(best, what, tape, TAPE);
  float hand = blend(egg(p - vec3(-110, 6, -4), vec3(7.0, 7.5, 9.0)), limb(p, vec3(-112, 5, 5), vec3(-111, -10, 14), 3.0, 2.4), 3.0);
  hand = min(hand, min(limb(p, vec3(-106, 5, 5), vec3(-104, -10, 14), 3.0, 2.4), limb(p, vec3(-117, 5, 4), vec3(-118, -9, 13), 2.9, 2.3)));
  hand = min(hand, egg(p - vec3(99, 193, 46), vec3(8.5, 6.5, 7.0)));
  hand = min(hand, min(limb(p, vec3(103, 195, 46), vec3(118, 204, 48), 2.8, 1.9), limb(p, vec3(104, 192, 47), vec3(121, 196, 50), 2.8, 1.9)));
  hand = min(hand, min(limb(p, vec3(102, 189, 48), vec3(117, 188, 53), 2.7, 1.8), limb(p, vec3(97, 197, 47), vec3(101, 208, 50), 2.8, 2.0)));
  nearer(best, what, hand, LEATHER);

  // Her head, all of it under the mask but for her chin, and her hair in a braid.
  vec3 q = on_face(p);
  float head = blend(egg(q - vec3(0, 3, -2), vec3(15.5, 19.5, 18.5)), egg(q - vec3(0, -11, 6), vec3(8.8, 11.0, 10.0)), 9.0);
  head = blend(head, limb(q, vec3(0, -1, 15.5), vec3(0, -5, 18.0), 2.0, 2.2), 4.0);
  nearer(best, what, head, FACE);
  // The mask has a blade over each eye, which goes on past her head.
  vec3 m = vec3(abs(q.x), q.yz);
  float blade = limb(m, vec3(3, 6, 17.0), vec3(16, 15, 6), 2.2, 1.6);
  blade = min(blade, limb(m, vec3(16, 15, 6), vec3(24, 34, -10), 1.6, 0.3));
  nearer(best, what, blade, MASK_EDGE);
  float braid = 1e9;
  vec3 last = vec3(-56, 200, -4);
  for (int i = 1; i <= 9; i++) {
    float t = float(i) / 9.0;
    vec3 next = vec3(mix(-56.0, 96.0, t), 200.0 + 54.0 * sin(t * 2.1) + 8.0 * sin(t * 6.0), -4.0 - 20.0 * t + 5.0 * sin(t * 7.0));
    braid = min(braid, limb(p, last, next, mix(7.0, 2.0, t - 0.11), mix(6.4, 1.4, t)));
    last = next;
  }
  braid += 0.9 * sin(p.x * 0.6 + abs(p.z + 8.0) * 0.5);
  nearer(best, what, braid * 0.7, HAIR);
  return best;
}

/// What she wears, at `p` with its surface turned to `n`.
Material worn(vec3 p, vec3 n) {
  Material m = Material(vec3(0.012), 0.0, vec2(0.2), vec3(0), vec3(0), 0.0);
  const vec3 JADE = vec3(0.008, 0.46, 0.24);
  const vec3 OWN = vec3(0.30, 0.165, 0.10);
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
    m.color = vec3(0.003);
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
    vec3 q = on_face(p);
    float x = abs(q.x);
    float eye = max(abs(q.y - 1.5 - (x - 8.0) * 0.45) - 2.5 * smoothstep(14.0, 6.0, x), abs(x - 7.6) - 5.2);
    m.color = JADE;
    m.rough = vec2(0.08);
    // Black from the brow up and at the back, in a point down to the nose.
    if (q.y > 9.0 + x * 0.55 - 5.0 * smoothstep(5.0, 0.0, x) || q.z < -3.0) m.color = vec3(0.008, 0.011, 0.010);
    if (q.y < -10.5 - x * 0.15 && q.z > 0.0) { m.color = OWN; m.rough = vec2(0.35); }
    if (q.y < -10.5 && q.y > -12.4 && x < 4.6 && q.z > 0.0) m.color = vec3(0.10, 0.012, 0.016);
    if (eye < 1.1 && q.z > 3.0) m.color = vec3(0.004);
    if (eye < 0.0 && q.z > 3.0) m.light = vec3(1.0, 0.90, 0.70) * 1.3;
  }
  return m;
}
