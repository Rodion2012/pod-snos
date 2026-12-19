out vec4 oColor;
uniform sampler2D uScene;
uniform vec3 uFeet, uSide, uAhead, uSun;
uniform float uSwing;
const vec3 SUN_LIGHT = vec3(3.6, 2.9, 2.05);
/* фигурка из коробок: ноги, торс, голова, каска, руки и тёмный щиток */
const int PARTS = 8;
const vec3 CEN[PARTS] = vec3[PARTS](
    vec3(-0.5, 1.25, 0.0), vec3(0.5, 1.25, 0.0), vec3(0.0, 3.45, 0.0), vec3(0.0, 5.0, 0.05),
    vec3(0.0, 5.62, 0.0), vec3(-1.36, 3.4, 0.0), vec3(1.36, 3.4, 0.0), vec3(0.0, 5.05, 0.64));
const vec3 HALF[PARTS] = vec3[PARTS](
    vec3(0.46, 1.25, 0.5), vec3(0.46, 1.25, 0.5), vec3(1.0, 0.95, 0.6), vec3(0.62, 0.6, 0.62),
    vec3(0.72, 0.28, 0.72), vec3(0.34, 1.0, 0.34), vec3(0.34, 1.0, 0.34), vec3(0.5, 0.16, 0.05));
const vec3 COL[PARTS] = vec3[PARTS](
    vec3(0.10, 0.15, 0.30), vec3(0.10, 0.15, 0.30), vec3(0.95, 0.45, 0.08), vec3(0.86, 0.62, 0.48),
    vec3(0.95, 0.78, 0.10), vec3(0.80, 0.38, 0.08), vec3(0.80, 0.38, 0.08), vec3(0.04, 0.07, 0.11));
const float PIV[PARTS] = float[PARTS](2.5, 2.5, 0.0, 0.0, 0.0, 4.3, 4.3, 0.0);
const float SW[PARTS] = float[PARTS](1.0, -1.0, 0.0, 0.0, 0.0, -1.0, 1.0, 0.0);

bool box(vec3 o, vec3 d, vec3 c, vec3 h, out float t, out vec3 n) {
    d += vec3(1e-6);
    vec3 inv = 1.0 / d, a = (c - h - o) * inv, b = (c + h - o) * inv;
    vec3 lo = min(a, b), hi = max(a, b);
    float t0 = max(max(lo.x, lo.y), lo.z), t1 = min(min(hi.x, hi.y), hi.z);
    if (t1 < max(t0, 0.0) || t0 < 0.0) return false;
    t = t0;
    n = t0 == lo.x ? vec3(-sign(d.x), 0.0, 0.0) : t0 == lo.y ? vec3(0.0, -sign(d.y), 0.0) : vec3(0.0, 0.0, -sign(d.z));
    return true;
}
/* ближайшая точка фигурки на луче: расстояние, цвет, нормаль в мировых осях */
bool figure(vec3 ro, vec3 rd, out float best, out vec3 col, out vec3 nrm) {
    vec3 rel = ro - uFeet;
    vec3 o = vec3(dot(rel, uSide), rel.y, dot(rel, uAhead)), d = vec3(dot(rd, uSide), rd.y, dot(rd, uAhead));
    best = 1e9;
    bool found = false;
    for (int i = 0; i < PARTS; i++) {
        float a = SW[i] * uSwing, ca = cos(a), sa = sin(a);
        vec3 po = o, pd = d;
        if (SW[i] != 0.0) { /* качаем вокруг бедра или плеча: луч поворачиваем в обратную сторону */
            vec2 oy = o.yz - vec2(PIV[i], 0.0);
            po.yz = vec2(PIV[i], 0.0) + vec2(oy.x * ca + oy.y * sa, -oy.x * sa + oy.y * ca);
            pd.yz = vec2(d.y * ca + d.z * sa, -d.y * sa + d.z * ca);
        }
        float t;
        vec3 n;
        if (box(po, pd, CEN[i], HALF[i], t, n) && t < best) {
            best = t;
            col = COL[i];
            nrm = n;
            if (SW[i] != 0.0) nrm.yz = vec2(n.y * ca - n.z * sa, n.y * sa + n.z * ca);
            found = true;
        }
    }
    if (found) nrm = uSide * nrm.x + vec3(0.0, 1.0, 0.0) * nrm.y + uAhead * nrm.z;
    return found;
}
void main() {
    float scene = texelFetch(uScene, ivec2(gl_FragCoord.xy), 0).a;
    vec3 sum = vec3(0.0);
    float cover = 0.0;
    const vec2 JIT[4] = vec2[4](vec2(-0.25, -0.125), vec2(0.125, -0.25), vec2(0.25, 0.125), vec2(-0.125, 0.25));
    for (int k = 0; k < 4; k++) {
        vec3 rd = ray_at(gl_FragCoord.xy + JIT[k], uF, uR, uU);
        float t;
        vec3 col, n;
        if (figure(uCam, rd, t, col, n) && t < scene - 0.05) {
            float ndl = max(dot(n, uSun), 0.0);
            vec3 light = SUN_LIGHT * ndl * 0.8 + vec3(0.55, 0.68, 0.9) * (0.5 + 0.5 * n.y) * 0.9 + vec3(0.25, 0.22, 0.15) * max(-n.y, 0.0);
            sum += col * col * light;
            cover += 1.0;
        }
    }
    cover *= 0.25;
    /* тень на земле: вытянутое пятно от ног в сторону от солнца */
    float shadow = 0.0;
    if (cover < 1.0 && scene < 20000.0) {
        vec3 rd = ray_at(gl_FragCoord.xy, uF, uR, uU), p = uCam + rd * scene;
        if (abs(p.y - uFeet.y) < 0.9) {
            vec2 sd = -uSun.xz / max(length(uSun.xz), 1e-3);
            float len = clamp(6.0 * length(uSun.xz) / max(uSun.y, 0.25), 2.0, 9.0);
            vec2 q = p.xz - uFeet.xz;
            float along = clamp(dot(q, sd), 0.0, len), dist = length(q - sd * along);
            float width = mix(1.1, 0.55, along / len);
            shadow = 0.42 * (1.0 - smoothstep(0.35 * width, width, dist));
        }
    }
    oColor = vec4(sum * 0.25, cover + (1.0 - cover) * shadow);
}
