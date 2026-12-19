layout(location = 0) out vec4 oLight;   /* освещённость, расстояние */
layout(location = 1) out vec4 oAlbedo;  /* sqrt(цвет), номер грани */
layout(location = 2) out vec4 oExtra;   /* то, что прибавляется поверх */

const ivec3 SIZE = ivec3(512, 64, 384); /* как SX, SY, SZ в core.h */
uniform usampler3D uVox, uOcc;
uniform vec2 uWrap; /* где окно мира лежит в текстуре: сдвиг по x и z, кратный 128; текстура по кругу */
ivec3 vt(ivec3 c) {
    int x = (c.x + int(uWrap.x)) & 511;
    int z = c.z + int(uWrap.y);
    if (z >= 384) z -= 384;
    return ivec3(x, z, c.y);
}
uniform vec3 uCam, uF, uR, uU, uSun;
uniform vec2 uRes, uJitter;
uniform int uGround, uFrame, uRays, uNumLamps, uNumFlash;
uniform float uTime, uTop;
uniform vec4 uLamps[40], uZones[40], uFlash[5];
uniform usampler3D uAtlas;          /* сетки тел, по 32 клетки на место */
uniform sampler2D uBodyData;        /* место и поворот каждого тела */
uniform int uNumBodies;
uniform int uUnder; /* камера под водой */
uniform vec3 uAllLo, uAllHi;

const uint EARTH = 1u, BRICK = 2u, CONCRETE = 3u, WOOD = 4u, METAL = 5u, GLASS = 6u, ROOF = 7u, CHARGE = 8u,
    GRASS = 9u, ASPHALT = 10u, MARK = 11u, SIDEWALK = 12u, PARQUET = 13u, TILE = 14u, CARPET = 15u, SAND = 16u,
    DIRT = 17u, PLASTER = 18u, PLASTER_B = 20u, PLASTER_G = 21u, DARKWOOD = 22u, WHITE = 23u, BLACK = 24u,
    RED = 25u, YELLOW = 28u, LEAF = 29u, TRUNK = 30u, BOOKS = 31u, GOODS = 32u, WATER = 33u, LAMP = 34u, ROOFRED = 36u,
    BURNING = 37u, BARREL = 38u;

const vec3 SUN_LIGHT = vec3(3.6, 2.9, 2.05);
const vec3 LAMP_LIGHT = vec3(1.0, 0.66, 0.36);

uint seed;
float rnd() {
    seed = seed * 747796405u + 2891336453u;
    uint w = ((seed >> ((seed >> 28u) + 4u)) ^ seed) * 277803737u;
    return float((w >> 22u) ^ w) * (1.0 / 4294967296.0);
}
float hash3(int x, int y, int z) {
    uint h = uint(x) * 374761393u ^ uint(y) * 668265263u ^ uint(z) * 1274126177u;
    h = (h ^ (h >> 13)) * 1103515245u;
    return float((h ^ (h >> 16)) & 1023u) / 1023.0;
}
float noise(vec2 p) {
    vec2 i = floor(p), f = p - i, s = f * f * (3.0 - 2.0 * f);
    int a = int(i.x), b = int(i.y);
    return mix(mix(hash3(a, b, 7), hash3(a + 1, b, 7), s.x), mix(hash3(a, b + 1, 7), hash3(a + 1, b + 1, 7), s.x), s.y);
}

uint vox(ivec3 c) {
    if (c.x < 0 || c.y < 0 || c.z < 0 || c.x >= SIZE.x || c.y >= SIZE.y || c.z >= SIZE.z) return 0u;
    uint m = texelFetch(uVox, vt(c), 0).r;
    return m >= 64u ? 0u : m; /* вода не заслоняет */
}
/* что луч прошёл по воде: где вошёл, через какую грань и сколько в ней */
float gWater, gWaterLen;
int gWaterAxis;
void wade(ivec3 c, uint m, vec3 ro, vec3 rd, float face, float leave, int axis) {
    float level = float(m - 64u) / 8.0;
    if (level < 1.0 && c.y + 1 < SIZE.y && texelFetch(uVox, vt(ivec3(c.x, c.y + 1, c.z)), 0).r >= 64u) level = 1.0;
    float top = float(c.y) + level, start = face;
    int side = axis;
    if (ro.y + rd.y * face > top + 0.001) {
        if (rd.y >= 0.0) return;
        start = (top - ro.y) / rd.y;
        side = 1;
        if (start >= leave) return;
    }
    if (gWater < 0.0) { gWater = start; gWaterAxis = side; }
    gWaterLen += max(leave - start, 0.0);
}

struct Hit { bool ok; float t; ivec3 cell; int axis; uint mat; int body; vec3 n, local, ln; };
Hit world_hit(float t, ivec3 c, int axis, uint m, vec3 rd) {
    vec3 n = vec3(0.0);
    n[axis] = rd[axis] > 0.0 ? -1.0 : 1.0;
    return Hit(true, t, c, axis, m, -1, n, vec3(0.0), n);
}
vec3 turn(vec4 q, vec3 v) { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }

/* луч против падающих и лежащих кусков */
void bodies(vec3 ro, vec3 rd, inout Hit best, float tmax, bool thru) {
    if (uNumBodies == 0) return;
    vec3 inv = 1.0 / rd;
    float limit = best.ok ? best.t : tmax;
    vec3 a0 = (uAllLo - ro) * inv, a1 = (uAllHi - ro) * inv, an = min(a0, a1), af = max(a0, a1);
    if (max(max(an.x, an.y), max(an.z, 0.0)) >= min(min(af.x, af.y), min(af.z, limit))) return;
    for (int i = 0; i < uNumBodies; i++) {
        vec4 blo = texelFetch(uBodyData, ivec2(4, i), 0), bhi = texelFetch(uBodyData, ivec2(5, i), 0);
        vec3 b0 = (blo.xyz - ro) * inv, b1 = (bhi.xyz - ro) * inv, bn = min(b0, b1), bf = max(b0, b1);
        if (max(max(bn.x, bn.y), max(bn.z, 0.0)) >= min(min(bf.x, bf.y), min(bf.z, limit))) continue;
        vec4 where = texelFetch(uBodyData, ivec2(0, i), 0), q = texelFetch(uBodyData, ivec2(1, i), 0),
             grid = texelFetch(uBodyData, ivec2(2, i), 0);
        vec3 size = vec3(blo.w, bhi.w, grid.w);
        vec4 back = vec4(-q.xyz, q.w);
        vec3 lo = turn(back, ro - where.xyz) + grid.xyz, ld = turn(back, rd);
        ld = mix(ld, vec3(1e-5), vec3(lessThan(abs(ld), vec3(1e-5))));
        vec3 li = 1.0 / ld, c0 = -lo * li, c1 = (size - lo) * li, cn = min(c0, c1), cf = max(c0, c1);
        float enter = max(max(cn.x, cn.y), max(cn.z, 0.0)), leave = min(min(cf.x, cf.y), min(cf.z, limit));
        if (enter >= leave) continue;
        int axis = cn.x > cn.y ? (cn.x > cn.z ? 0 : 2) : (cn.y > cn.z ? 1 : 2);
        ivec3 isize = ivec3(size), origin = ivec3(int(where.w) % 4, (int(where.w) / 4) % 4, int(where.w) / 16) * 32;
        ivec3 cell = clamp(ivec3(floor(lo + ld * (enter + 0.001))), ivec3(0), isize - 1);
        ivec3 step_ = ivec3(sign(ld));
        vec3 next = (vec3(cell) + step(0.0, ld) - lo) * li, delta = abs(li);
        float t = enter;
        for (int k = 0; k < 100; k++) {
            uint m = texelFetch(uAtlas, origin + cell, 0).r;
            if (m != 0u && !(thru && m == GLASS)) {
                vec3 ln = vec3(0.0);
                ln[axis] = ld[axis] > 0.0 ? -1.0 : 1.0;
                best = Hit(true, t, cell, axis, m, i, turn(q, ln), lo + ld * t, ln);
                limit = t;
                break;
            }
            if (next.x < next.y && next.x < next.z) { axis = 0; t = next.x; next.x += delta.x; cell.x += step_.x; }
            else if (next.y < next.z) { axis = 1; t = next.y; next.y += delta.y; cell.y += step_.y; }
            else { axis = 2; t = next.z; next.z += delta.z; cell.z += step_.z; }
            if (t >= leave || any(lessThan(cell, ivec3(0))) || any(greaterThanEqual(cell, isize))) break;
        }
    }
}

Hit world_trace(vec3 ro, vec3 rd, float tmax, bool thru) {
    Hit h = Hit(false, 0.0, ivec3(0), 1, 0u, -1, vec3(0, 1, 0), vec3(0.0), vec3(0, 1, 0));
    gWater = -1.0;
    gWaterLen = 0.0;
    rd = mix(rd, vec3(1e-5), vec3(lessThan(abs(rd), vec3(1e-5))));
    vec3 inv = 1.0 / rd, pos = step(0.0, rd);
    vec3 a = -ro * inv, b = (vec3(float(SIZE.x), uTop, float(SIZE.z)) - ro) * inv;
    vec3 tn = min(a, b), tf = max(a, b);
    float enter = max(max(tn.x, tn.y), max(tn.z, 0.0)), leave = min(min(tf.x, tf.y), min(tf.z, tmax));
    if (enter >= leave) return h;
    int axis = tn.x > tn.y ? (tn.x > tn.z ? 0 : 2) : (tn.y > tn.z ? 1 : 2);
    float face = enter, t = enter + 0.0007;
    for (int i = 0; i < 320; i++) {
        ivec3 c = ivec3(floor(ro + rd * t));
        if (c.x < 0 || c.y < 0 || c.z < 0 || c.x >= SIZE.x || c.y >= SIZE.y || c.z >= SIZE.z) break;
        vec3 far;
        if (texelFetch(uOcc, vt(c) >> 2, 0).r == 0u) {
            far = ((vec3(c >> 2) + pos) * 4.0 - ro) * inv;
        } else {
            uint m = texelFetch(uVox, vt(c), 0).r;
            far = (vec3(c) + pos - ro) * inv;
            if (m >= 64u) wade(c, m, ro, rd, face, min(far.x, min(far.y, far.z)), axis);
            else if (m != 0u && !(thru && m == GLASS)) return world_hit(face, c, axis, m, rd);
        }
        if (far.x < far.y && far.x < far.z) { face = far.x; axis = 0; }
        else if (far.y < far.z) { face = far.y; axis = 1; }
        else { face = far.z; axis = 2; }
        t = max(face, t) + 0.0007;
        if (t >= leave) break;
    }
    return h;
}
Hit trace(vec3 ro, vec3 rd, float tmax, bool thru) {
    Hit h = world_trace(ro, rd, tmax, thru);
    rd = mix(rd, vec3(1e-5), vec3(lessThan(abs(rd), vec3(1e-5))));
    bodies(ro, rd, h, tmax, thru);
    return h;
}

/* живой огонь на горящих кубиках */
vec3 fire(vec3 p) {
    vec2 q = vec2(p.x + p.z, p.y * 1.4 - uTime * 3.5);
    float n = noise(q * 1.7) * 0.6 + noise(q * 4.1 + vec2(0.0, -uTime * 4.0)) * 0.4;
    return mix(vec3(0.35, 0.02, 0.0), vec3(7.0, 2.6, 0.35), smoothstep(0.35, 0.8, n));
}
vec3 base_color(uint m) {
    const vec3 table[39] = vec3[39](
        vec3(0), vec3(112, 128, 84), vec3(164, 84, 64), vec3(170, 167, 158), vec3(150, 112, 74), vec3(108, 122, 138),
        vec3(132, 196, 218), vec3(84, 72, 82), vec3(245, 40, 30), vec3(100, 134, 58), vec3(70, 72, 78),
        vec3(218, 216, 206), vec3(164, 158, 148), vec3(168, 116, 70), vec3(204, 198, 186), vec3(146, 50, 60),
        vec3(208, 182, 128), vec3(134, 106, 78), vec3(218, 208, 190), vec3(228, 190, 122), vec3(116, 158, 184),
        vec3(152, 182, 140), vec3(100, 66, 44), vec3(228, 230, 234), vec3(34, 36, 42), vec3(182, 46, 40),
        vec3(46, 90, 170), vec3(56, 138, 80), vec3(234, 180, 44), vec3(74, 130, 48), vec3(104, 76, 52),
        vec3(150, 100, 80), vec3(186, 150, 100), vec3(32, 74, 96), vec3(255, 228, 170), vec3(235, 232, 210),
        vec3(164, 62, 46), vec3(60, 36, 24), vec3(176, 40, 34));
    return table[int(min(m, 38u))] / 255.0;
}

float band(float v, float w) { return step(fract(v), w); }
/* паз с мягкими краями: 1 в шве, 0 на поверхности */
float groove(float v, float w) {
    float f = abs(fract(v - w * 0.5 + 0.5) - 0.5);
    return 1.0 - smoothstep(w * 0.35, w * 0.75, f);
}

/* высота рельефа в долях кубика */
float relief(uint m, vec2 q) {
    if (m == BRICK) {
        float row = floor(q.y * 2.0), x = q.x + mod(row, 2.0) * 0.5;
        return -0.07 * max(groove(q.y * 2.0, 0.14), groove(x, 0.07)) + 0.018 * noise(q * 7.0);
    }
    if (m == WOOD) return -0.05 * groove(q.x * 2.0, 0.09) + 0.006 * noise(q * vec2(9.0, 0.8));
    if (m == DARKWOOD) return -0.04 * groove(q.y, 0.08);
    if (m == PARQUET) return -0.012 * max(groove(q.y * 1.5, 0.08), groove(q.x / 4.0 + floor(q.y * 1.5) * 0.43, 0.02));
    if (m == TILE) return -0.02 * max(groove(q.x / 2.0, 0.05), groove(q.y / 2.0, 0.05));
    if (m == SIDEWALK) return -0.08 * max(groove(q.x / 3.0, 0.05), groove(q.y / 3.0, 0.05)) + 0.015 * noise(q * 5.0);
    if (m == CONCRETE) return -0.06 * max(groove(q.x / 4.0, 0.025), groove(q.y / 4.0, 0.025)) + 0.02 * noise(q * 3.0);
    if (m == ROOF || m == ROOFRED) return 0.1 * fract(q.y * 2.0) * step(0.001, q.y);
    if (m == METAL) return 0.04 * smoothstep(0.3, 0.45, abs(fract(q.x * 2.0) - 0.5));
    if (m == ASPHALT) return 0.02 * noise(q * 7.0);
    if (m == GRASS) return 0.11 * noise(q * 4.3);
    if (m == PLASTER || m == PLASTER_B || m == PLASTER_G || m == 19u)
        return m == PLASTER_B ? 0.06 * fract(q.y * 2.0) : 0.012 * noise(q * 6.0);
    if (m == CARPET) return 0.02 * noise(q * 11.0);
    if (m == SAND || m == DIRT || m == EARTH) return 0.06 * noise(q * 3.0);
    return 0.0;
}

vec3 pattern(uint mat, vec3 p, ivec3 cell, int axis, float detail) {
    float a = axis == 0 ? p.z : p.x, b = axis == 1 ? p.z : p.y;
    vec3 base = base_color(mat), c = base;
    float cube = hash3(cell.x, cell.y, cell.z) - 0.5;
    float grain = hash3(int(floor(a * 11.0)), int(floor(b * 11.0)), axis) - 0.5;
    float k = 1.0 + (cube * 0.08 + grain * 0.12) * detail;
    if (mat == EARTH) {
        float r = length(p.xz - 64.0);
        float soil = clamp((34.0 + noise(p.xz * 0.13) * 16.0 - r) * 0.16, 0.0, 1.0);
        vec3 grass = mix(vec3(86, 118, 56), vec3(138, 142, 74), noise(p.xz * 0.31)) / 255.0;
        vec3 dirt = mix(vec3(150, 126, 98), vec3(118, 102, 86), noise(p.xz * 0.7)) / 255.0;
        c = mix(grass, dirt, soil);
        k = 1.0 + (hash3(int(floor(p.x * 5.0)), int(floor(p.z * 5.0)), 3) - 0.5) * 0.25 * detail;
    } else if (mat == BRICK) {
        if (axis != 1) {
            float row = floor(b * 2.0), x = a + mod(row, 2.0) * 0.5;
            float tone_ = hash3(int(floor(x)), int(row), cell.x ^ cell.z) - 0.5;
            k = 1.0 + (tone_ * 0.34 + grain * 0.1 + (noise(vec2(a, b) * 9.0) - 0.5) * 0.18) * detail;
            float mortar = max(groove(b * 2.0, 0.14), groove(x, 0.07));
            c = mix(base, vec3(190, 180, 166) / 255.0, mortar * 0.75 * detail);
        }
    } else if (mat == CONCRETE) {
        k += (noise(vec2(a, b) * 1.3) - 0.5) * 0.11 + (noise(vec2(a, b) * 6.0) - 0.5) * 0.05 * detail;
        k *= 1.0 - 0.25 * detail * max(band(a / 4.0, 0.015), band(b / 4.0, 0.015));
    } else if (mat == WOOD) {
        int plank = int(floor(a * 2.0));
        k = 1.0 + ((hash3(plank, 5, 1) - 0.5) * 0.3 + (noise(vec2(a * 9.0, b * 0.8)) - 0.5) * 0.35
            + (noise(vec2(a * 30.0, b * 1.7)) - 0.5) * 0.18) * detail;
        k *= 1.0 - 0.4 * detail * band(a * 2.0, 0.08);
    } else if (mat == METAL) {
        k = 1.0 + grain * 0.06 * detail;
        c = mix(base, vec3(138, 84, 52) / 255.0, clamp((noise(vec2(a, b) * 0.9) - 0.6) * 3.0, 0.0, 0.7));
    } else if (mat == ROOF) {
        float row = floor(p.z * 2.0);
        k = 1.0 + (hash3(int(floor(p.x * 1.5 + mod(row, 2.0) * 0.5)), int(row), 9) - 0.5) * 0.3 * detail;
        k *= 1.0 - 0.35 * detail * band(p.z * 2.0, 0.16);
    } else if (mat == CHARGE) {
        k = band(b * 3.0, 0.3) > 0.5 ? 0.45 : 1.0;
    } else if (mat == GRASS) {
        c = mix(vec3(88, 126, 46), vec3(146, 160, 74), noise(p.xz * 0.31)) / 255.0;
        c = mix(c, vec3(62, 102, 44) / 255.0, clamp((noise(p.xz * 0.08) - 0.55) * 3.0, 0.0, 1.0));
        c *= mix(1.0, 0.7 + 0.45 * noise(p.xz * 0.025), clamp((length(p.xz - vec2(192.0, 144.0)) - 230.0) / 80.0, 0.0, 1.0));
        float blade = noise(vec2(p.x * 9.0 + noise(p.xz * 3.0) * 4.0, (p.z + p.y) * 9.0)) - 0.5;
        k = 0.92 + blade * 0.6 * detail * detail;
        float flower = hash3(int(floor(p.x * 3.0)), int(floor(p.z * 3.0)), 21);
        if (axis == 1 && flower > 0.985 && detail > 0.5) c = flower > 0.993 ? vec3(0.95, 0.92, 0.85) : vec3(0.95, 0.78, 0.2);
    } else if (mat == ASPHALT) {
        float speck = hash3(int(floor(a * 9.0)), int(floor(b * 9.0)), 11) - 0.5;
        k = 1.0 + speck * 0.3 * detail + (noise(vec2(a, b) * 0.21) - 0.5) * 0.24;
        if (abs(noise(vec2(a, b) * 0.33) - 0.5) < 0.012) k *= 1.0 - 0.4 * detail;
    } else if (mat == MARK) {
        k = 1.0 - clamp((noise(vec2(a, b) * 1.7) - 0.55) * 1.6, 0.0, 0.45) * detail;
    } else if (mat == SIDEWALK) {
        float tone_ = hash3(int(floor(a / 3.0)), int(floor(b / 3.0)), 13) - 0.5;
        k = 1.0 + (tone_ * 0.16 + grain * 0.14) * detail;
        k *= 1.0 - 0.3 * detail * max(band(a / 3.0, 0.035), band(b / 3.0, 0.035));
    } else if (mat == SAND || mat == DIRT) {
        k = 1.0 + grain * 0.3 * detail + (noise(vec2(a, b) * 0.6) - 0.5) * 0.25;
    } else if (mat == PARQUET) {
        int row = int(floor(b * 1.5));
        float x = a / 4.0 + float((row * 3) % 7) / 7.0;
        k = 1.0 + ((hash3(int(floor(x)), row, 17) - 0.5) * 0.34 + (noise(vec2(a * 0.7, b * 11.0)) - 0.5) * 0.24) * detail;
        k *= 1.0 - 0.34 * detail * max(band(b * 1.5, 0.05), band(x, 0.015));
    } else if (mat == TILE) {
        k = ((int(floor(a / 2.0)) + int(floor(b / 2.0))) & 1) != 0 ? 1.08 : 0.72;
        k += (noise(vec2(a, b) * 2.0) - 0.5) * 0.08;
        k *= 1.0 - 0.25 * detail * max(band(a / 2.0, 0.035), band(b / 2.0, 0.035));
    } else if (mat == CARPET || (mat >= RED && mat <= YELLOW)) {
        k = 1.0 + (hash3(int(floor(a * 11.0)), int(floor(b * 11.0)), 19) - 0.5) * 0.18 * detail;
    } else if (mat >= PLASTER && mat <= PLASTER_G) {
        k = 1.0 + (noise(vec2(a, b) * 2.3) - 0.5) * 0.09 * detail + grain * 0.04 * detail;
        if (axis != 1 && p.y < 2.8) k *= 0.62;
        if (mat == PLASTER_B && axis != 1) k *= 1.0 - 0.22 * detail * band(b * 2.0, 0.1);
    } else if (mat == DARKWOOD) {
        k = 1.0 + (noise(vec2(a * 9.0, b * 0.9)) - 0.5) * 0.45 * detail;
        k *= 1.0 - 0.3 * detail * band(b, 0.05);
    } else if (mat == BOOKS || mat == GOODS) {
        const vec3 pal[8] = vec3[8](vec3(170, 58, 48), vec3(52, 92, 150), vec3(62, 124, 80), vec3(214, 170, 62),
            vec3(230, 222, 204), vec3(120, 70, 130), vec3(60, 140, 150), vec3(190, 112, 60));
        if (axis == 1) return (mat == BOOKS ? vec3(206, 194, 168) : vec3(176, 148, 104)) / 255.0;
        float per = mat == BOOKS ? 3.0 : 2.0;
        float h = hash3(int(floor(a * per)), int(floor(b)), cell.x + cell.z);
        c = mix(base, pal[int(h * 7.99)] / 255.0, detail);
        float fa = fract(a * per), fb = fract(b);
        k = 1.0;
        if (detail > 0.3) {
            if (fa < 0.1) k = 0.45;
            if (mat == BOOKS) {
                if (fb > 0.78 + h * 0.2) k = 0.3;
                else if (fb > 0.56 && fb < 0.66) c = vec3(222, 190, 112) / 255.0;
            } else {
                if (fb > 0.84) k = 0.4;
                else if (fb > 0.3 && fb < 0.58 && fa > 0.22 && fa < 0.86) c = vec3(238, 232, 214) / 255.0;
            }
        }
    } else if (mat == LEAF) {
        float n = hash3(int(floor(p.x * 5.0)), int(floor(p.y * 5.0)), int(floor(p.z * 5.0))) - 0.5;
        c = mix(vec3(54, 108, 40), vec3(128, 166, 54), hash3(cell.x, cell.y, cell.z)) / 255.0;
        k = 1.0 + n * 0.75 * detail;
    } else if (mat == TRUNK) {
        k = 1.0 + (noise(vec2((a + p.x) * 6.0, b * 1.3)) - 0.5) * 0.7 * detail;
    } else if (mat == ROOFRED) {
        float row = floor((p.y + p.z) * 2.0);
        k = 1.0 + (hash3(int(floor(p.x * 1.4 + mod(row, 2.0) * 0.5)), int(row), 9) - 0.5) * 0.34 * detail;
        k *= 1.0 - 0.3 * detail * band((p.y + p.z) * 2.0, 0.16);
    } else if (mat == BARREL) {
        float y = fract(p.y / 2.0);
        k = 1.0 + grain * 0.1 * detail;
        if (axis != 1 && abs(y - 0.5) < 0.14) c = vec3(0.92, 0.82, 0.25);
        if (axis != 1 && (abs(y - 0.5) > 0.44)) k = 0.55;
        if (axis == 1) k = 0.7;
    } else {
        k = 1.0 + cube * 0.08;
    }
    return c * k;
}

vec3 sky(vec3 d, bool disc) {
    float up = max(d.y, 0.0);
    vec3 c = mix(vec3(0.60, 0.70, 0.82), vec3(0.075, 0.21, 0.58), pow(up, 0.55));
    float s = max(dot(d, uSun), 0.0);
    c += vec3(1.0, 0.68, 0.36) * (pow(s, 8.0) * 0.22 + pow(s, 90.0) * 0.5);
    if (disc && s > 0.99955) c += vec3(26.0, 20.0, 13.0);
    if (d.y > 0.01) {
        vec2 q = d.xz / (d.y + 0.14) * 1.5 + vec2(uTime * 0.012, uTime * 0.005);
        float n = noise(q) * 0.52 + noise(q * 2.6) * 0.27 + noise(q * 6.3) * 0.14 + noise(q * 15.0) * 0.07;
        float cover = smoothstep(0.5, 0.78, n) * min(d.y * 7.0, 1.0);
        float m = noise(q + uSun.xz * 0.25) * 0.52 + noise((q + uSun.xz * 0.25) * 2.6) * 0.27 + 0.1;
        vec3 cloud = mix(vec3(1.15, 1.08, 0.98), vec3(0.45, 0.50, 0.64), smoothstep(0.45, 0.85, m));
        cloud += vec3(1.0, 0.75, 0.5) * pow(s, 12.0) * (1.0 - cover) * 1.5;
        c = mix(c, cloud, cover * 0.95);
    }
    if (d.y < 0.11 && d.y > -0.03) {
        float a = atan(d.z, d.x);
        float far = 0.028 + noise(vec2(a * 9.0, 0.0)) * 0.045 + noise(vec2(a * 40.0, 3.0)) * 0.012;
        float near = 0.008 + noise(vec2(a * 16.0, 5.0)) * 0.03 + noise(vec2(a * 140.0, 7.0)) * 0.006;
        if (d.y < far) c = mix(vec3(0.17, 0.27, 0.40), c, 0.25);
        if (d.y < near) c = mix(vec3(0.05, 0.11, 0.09), c, 0.2);
    }
    return c;
}
vec3 sky_light(vec3 n) {
    return mix(vec3(0.16, 0.13, 0.09), vec3(0.34, 0.47, 0.78), 0.5 + 0.5 * n.y);
}
float sky_open(vec3 p) {
    ivec3 c = ivec3(floor(p));
    for (int k = 1; k < 14; k++) {
        if (float(c.y + k) >= uTop) break;
        if (vox(c + ivec3(0, k, 0)) != 0u) return 0.22 + 0.03 * float(k);
    }
    return 1.0;
}
float lamp_power(int i, vec3 p, vec3 n) {
    vec4 z = uZones[i];
    if (p.x < z.x || p.z < z.y || p.x > z.z || p.z > z.w) return 0.0;
    vec3 v = uLamps[i].xyz - p;
    float d2 = dot(v, v);
    if (d2 > 1100.0) return 0.0;
    float facing = dot(n, v) * inversesqrt(d2 + 0.01);
    if (facing <= 0.0) return 0.0;
    return (0.2 + 0.8 * facing) / (1.0 + d2 / 22.0) * (1.0 - d2 / 1100.0);
}

/* что видит отражённый или рассеянный луч */
vec3 radiance(vec3 ro, vec3 rd, float tmax, bool diffuse) {
    Hit h = trace(ro, rd, tmax, true);
    if (!h.ok) {
        float t = (2.0 - ro.y) / rd.y;
        if (rd.y < -0.001 && t > 0.0 && t < tmax) { h = world_hit(t, ivec3(0), 1, uint(uGround), rd); }
        else return sky(rd, false) * (diffuse ? 1.25 : 1.0);
    }
    if (h.mat == LAMP) return diffuse ? vec3(0.0) : LAMP_LIGHT * 4.0;
    vec3 n = h.n;
    vec3 p = ro + rd * h.t + n * 0.02;
    if (h.mat == BURNING) return fire(p) * (diffuse ? 0.7 : 1.0);
    vec3 alb = h.mat == EARTH ? vec3(0.42, 0.44, 0.28) : base_color(h.mat);
    alb = pow(alb, vec3(2.2));
    float ndl = max(dot(n, uSun), 0.0);
    if (ndl > 0.0 && trace(p, uSun, 90.0, true).ok) ndl = 0.0;
    vec3 light = SUN_LIGHT * ndl + sky_light(n) * sky_open(p);
    float best = 0.0;
    for (int i = 0; i < uNumLamps; i++) best = max(best, lamp_power(i, p, n));
    light += LAMP_LIGHT * best * 2.6;
    return alb * light;
}

vec3 cosine_dir(vec3 n) {
    float z = rnd() * 2.0 - 1.0, a = rnd() * PI;
    vec3 s = vec3(sqrt(1.0 - z * z) * vec2(cos(a), sin(a)), z);
    return normalize(n + s * 0.999);
}

float corner_ao(ivec3 cell, ivec3 n, int axis, vec3 p) {
    int ua = (axis + 1) % 3, va = (axis + 2) % 3;
    ivec3 f = cell + n, du = ivec3(0), dv = ivec3(0);
    du[ua] = 1;
    dv[va] = 1;
#define SOLID(c) (((c).y < 2 || vox(c) != 0u) ? 1.0 : 0.0)
    float l = SOLID(f - du), r = SOLID(f + du), d = SOLID(f - dv), u = SOLID(f + dv);
#define CORNER(a, b, c) (((a) * (b)) > 0.5 ? 0.0 : (3.0 - (a) - (b) - SOLID(c)) / 3.0)
    float x = clamp(p[ua] - float(cell[ua]), 0.0, 1.0), y = clamp(p[va] - float(cell[va]), 0.0, 1.0);
    float low = mix(CORNER(l, d, f - du - dv), CORNER(r, d, f + du - dv), x);
    float high = mix(CORNER(l, u, f - du + dv), CORNER(r, u, f + du + dv), x);
    return mix(low, high, y);
}

void main() {
    seed = uint(gl_FragCoord.x) * 1973u + uint(gl_FragCoord.y) * 9277u + uint(uFrame) * 26699u;
    rnd();
    vec2 ndc = (gl_FragCoord.xy + uJitter) / uRes * 2.0 - 1.0;
    vec3 rd = normalize(uF + uR * ndc.x * FOV * uRes.x / uRes.y + uU * ndc.y * FOV);
    Hit h = trace(uCam, rd, 500.0, false);
    float water = gWater, depth = gWaterLen;
    int water_axis = gWaterAxis;

    /* стекло: отражение сверху, за ним видно то, что позади */
    vec3 extra = vec3(0.0), tint = vec3(1.0);
    bool frame_bar = false;
    if (h.ok && h.mat == GLASS) {
        vec3 gp = uCam + rd * h.t;
        float a = h.axis == 0 ? gp.z : gp.x;
        if (fract(a / 4.0 + 0.015) < 0.03 || (h.axis != 1 && fract(gp.y / 4.0 + 0.015) < 0.03)) frame_bar = true;
        else {
            vec3 n = vec3(0.0);
            n[h.axis] = rd[h.axis] > 0.0 ? -1.0 : 1.0;
            vec3 r = reflect(rd, n);
            float e = 1.0 - abs(dot(rd, n));
            float fres = 0.06 + 0.8 * e * e * e * e;
            if (uRays == 1) extra += radiance(gp + n * 0.02, r, 110.0, false) * fres;
            else extra += sky(r, false) * fres;
            extra += SUN_LIGHT * pow(max(dot(r, uSun), 0.0), 500.0) * 2.0;
            tint = vec3(0.82, 0.93, 0.96) * (1.0 - fres);
            h = trace(uCam, rd, 500.0, true);
            water = gWater;
            depth = gWaterLen;
            water_axis = gWaterAxis;
        }
    }

    float t = h.t;
    ivec3 cell = h.cell;
    int axis = h.axis, body = h.ok ? h.body : -1;
    uint mat = h.mat;
    if (!h.ok) {
        t = (2.0 - uCam.y) / rd.y;
        if (rd.y < -0.0002 && t > 0.0 && t < 6000.0) {
            vec3 p = uCam + rd * t;
            cell = ivec3(floor(p.x), 1, floor(p.z));
            mat = uint(uGround);
            axis = 1;
        } else {
            if (water >= 0.0) {
                extra += vec3(0.02, 0.11, 0.14) * (1.0 - exp(-depth * 0.2));
                tint *= exp(-depth * vec3(0.3, 0.12, 0.08));
            }
            oLight = vec4(0.0, 0.0, 0.0, 30000.0);
            oAlbedo = vec4(0.0);
            oExtra = vec4(sky(rd, true) * tint + extra, 1.0);
            return;
        }
    }
    if (frame_bar) mat = WHITE;
    vec3 p = uCam + rd * t;

    /* вода перед поверхностью: отражение, преломлённый свет и толща */
    bool sunk = false;
    if (water >= 0.0 && water < t) {
        float path = min(depth, t - water);
        sunk = true;
        if (uUnder == 1) {
            extra += vec3(0.015, 0.10, 0.13) * (1.0 - exp(-path * 0.09));
            tint *= exp(-path * vec3(0.12, 0.05, 0.035));
        } else {
            vec3 wp = uCam + rd * water, wn = vec3(0.0);
            wn[water_axis] = rd[water_axis] > 0.0 ? -1.0 : 1.0;
            if (water_axis == 1 && wn.y > 0.0) {
                vec2 w1 = wp.xz * 0.9 + uTime * vec2(0.6, 0.4), w2 = wp.xz * 2.3 - uTime * vec2(0.45, 0.8);
                wn = normalize(vec3(noise(w1) - 0.5 + 0.55 * (noise(w2) - 0.5), 4.2,
                                    noise(w1.yx + 9.0) - 0.5 + 0.55 * (noise(w2.yx + 4.0) - 0.5)));
            }
            float facing = 1.0 - min(abs(dot(rd, wn)), 1.0);
            float fres = 0.03 + 0.85 * facing * facing * facing * facing;
            vec3 r = reflect(rd, wn);
            r.y = water_axis == 1 ? abs(r.y) : r.y;
            vec3 seen = uRays == 1 ? radiance(wp + wn * 0.03, r, 120.0, false) : sky(r, false);
            extra += seen * fres * tint;
            extra += vec3(0.018, 0.105, 0.13) * (1.0 - exp(-path * 0.28)) * (1.0 - fres) * tint;
            extra += SUN_LIGHT * pow(max(dot(r, uSun), 0.0), 350.0) * 2.2 * tint;
            tint *= exp(-path * vec3(0.32, 0.11, 0.075)) * (1.0 - fres);
        }
    }
    ivec3 ni = ivec3(0);
    ni[axis] = rd[axis] > 0.0 ? -1 : 1;
    vec3 n = vec3(ni);
    /* у куска рисунок живёт в его собственных координатах и крутится вместе с ним */
    vec3 tp = p;
    bool moving = false;
    if (body >= 0) {
        n = h.n;
        ni = ivec3(h.ln);
        tp = h.local;
        moving = texelFetch(uBodyData, ivec2(3, body), 0).x > 0.5;
    }
    vec3 from = p + n * 0.012;
    float detail = clamp(1.0 - (t - 45.0) / 90.0, 0.0, 1.0);
    vec3 alb = pattern(mat, tp, cell, axis, detail);
    float face_id = body >= 0 ? 7.0 : float(axis * 2 + (ni[axis] > 0 ? 1 : 0) + 1);

    /* рельеф: наклоняем нормаль по разности высот */
    vec2 q = vec2(axis == 0 ? tp.z : tp.x, axis == 1 ? tp.z : tp.y);
    vec3 ta = axis == 0 ? vec3(0, 0, 1) : vec3(1, 0, 0), tb = axis == 1 ? vec3(0, 0, 1) : vec3(0, 1, 0);
    vec3 nb = n;
    if (detail > 0.01 && body < 0) {
        const float e = 0.025;
        float h0 = relief(mat, q);
        vec2 g = vec2(relief(mat, q + vec2(e, 0.0)) - h0, relief(mat, q + vec2(0.0, e)) - h0) / e;
        g = clamp(g, -1.5, 1.5) * detail * clamp(1.0 - t / 90.0, 0.0, 1.0);
        nb = normalize(n - ta * g.x - tb * g.y);
    }

    /* лужи и вода */
    float wet = 0.0;
    if (!sunk && body < 0 && axis == 1 && (mat == EARTH || mat == ASPHALT)) {
        float puddle = noise(p.xz * 0.16 + vec2(31.0, 7.0));
        float soil = mat == EARTH ? clamp((31.0 - length(p.xz - 64.0)) * 0.2, 0.0, 1.0) : 1.0;
        wet = clamp((puddle - 0.6) * 7.0 + (noise(p.xz * 1.1) - 0.5) * 0.35, 0.0, 1.0) * soil;
        nb = normalize(mix(nb, n, wet));
    }
    if (mat == WATER) {
        vec2 w1 = p.xz * 1.9 + uTime * vec2(0.7, 0.45), w2 = p.xz * 3.7 - uTime * vec2(0.5, 0.9);
        nb = normalize(n + vec3(noise(w1) - 0.5 + 0.5 * (noise(w2) - 0.5), 0.0,
                                noise(w1.yx + 9.0) - 0.5 + 0.5 * (noise(w2.yx + 4.0) - 0.5)) * 0.22);
    }

    vec3 albedo = pow(clamp(alb, 0.0, 1.0), vec3(2.2)) * tint;
    if (sunk) { /* блики только там, где поверхность сама в воде, а не выше неё */
        ivec3 wet = clamp(ivec3(floor(p - rd * 0.05)), ivec3(0), SIZE - 1);
        sunk = texelFetch(uVox, vt(wet), 0).r >= 64u;
    }
    if (sunk) { /* солнечные блики на дне */
        float c1 = noise(p.xz * 1.1 + p.y + uTime * vec2(0.8, 0.5)), c2 = noise(p.xz * 1.4 - uTime * vec2(0.6, 0.9));
        float ripple = 1.0 - min(abs(c1 - c2) * 3.5, 1.0);
        albedo *= 0.85 + 0.9 * ripple * ripple * ripple;
    }
    float ao = body < 0 ? corner_ao(cell, ni, axis, p) : 0.85;
    vec3 light = vec3(0.0);

    if (mat == LAMP || mat == BURNING) {
        oLight = vec4(0.0, 0.0, 0.0, t);
        oAlbedo = vec4(0.0, 0.0, 0.0, face_id / 8.0);
        oExtra = vec4((mat == LAMP ? vec3(4.6, 3.4, 2.0) : fire(p)) * tint + extra, 1.0);
        return;
    }

    /* солнце с мягкой тенью */
    float ndl = max(dot(nb, uSun), 0.0);
    float sun = 0.0;
    if (dot(n, uSun) > 0.0 && ndl > 0.0) {
        vec3 sd = normalize(uSun + (vec3(rnd(), rnd(), rnd()) - 0.5) * 0.05);
        Hit s = trace(from, sd, 120.0, true);
        if (!s.ok || (s.mat == LEAF && rnd() < 0.25)) sun = 1.0;
    }
    light += SUN_LIGHT * ndl * sun;

    /* лампы: два самых сильных источника, тень к случайной точке плафона */
    if (uNumLamps > 0) {
        float best1 = 0.0, best2 = 0.0;
        int pick1 = -1, pick2 = -1;
        for (int i = 0; i < uNumLamps; i++) {
            float w = lamp_power(i, from, n);
            if (w > best1) { best2 = best1; pick2 = pick1; best1 = w; pick1 = i; }
            else if (w > best2) { best2 = w; pick2 = i; }
        }
        for (int k = 0; k < 2; k++) {
            int i = k == 0 ? pick1 : pick2;
            float w = k == 0 ? best1 : best2;
            if (i < 0 || w < 0.008) continue;
            vec3 v = uLamps[i].xyz + (vec3(rnd(), rnd(), rnd()) - 0.5) * 1.1 - from;
            float dist = length(v);
            Hit s = trace(from, v / dist, dist, true);
            if (s.ok && s.mat != LAMP && s.t < dist - 0.7) continue;
            light += LAMP_LIGHT * w * 3.3 * (0.7 + 0.3 * ao);
        }
    }

    /* небо и переотражённый свет */
    if (uRays == 1 && !moving) {
        vec3 gi = radiance(from, cosine_dir(n), 56.0, true);
        light += min(gi, vec3(5.0)) * (0.7 + 0.3 * ao) + vec3(0.012);
    } else {
        light += sky_light(n) * sky_open(from) * (0.3 + 0.7 * ao);
    }

    /* вспышки взрывов */
    for (int i = 0; i < uNumFlash; i++) {
        vec3 v = uFlash[i].xyz - from;
        float d2 = dot(v, v), dist = sqrt(d2);
        vec3 dir = v / max(dist, 0.01);
        float facing = max(dot(nb, dir), 0.0) * 0.8 + 0.2;
        if (dist < 70.0) {
            Hit s = trace(from, dir, max(dist - 1.0, 0.0), true);
            if (s.ok) continue;
        }
        extra += albedo * vec3(14.0, 6.0, 1.6) * uFlash[i].w * uFlash[i].w * facing / (1.0 + d2 / 60.0);
    }

    /* отражения */
    float mirror = 0.0, rough = 0.0;
    float e = 1.0 - abs(dot(rd, nb));
    float edge = e * e * e * e;
    if (mat == METAL) { mirror = 0.12 + 0.45 * edge; rough = 0.06; }
    else if (mat == WATER) { mirror = 0.12 + 0.85 * edge; rough = 0.004; }
    else if (mat == TILE) { mirror = 0.05 + 0.4 * edge; rough = 0.03; }
    else if (mat == BLACK) { mirror = 0.07 + 0.5 * edge; rough = 0.01; }
    else if (mat == PARQUET) { mirror = 0.03 + 0.35 * edge; rough = 0.08; }
    else if (mat == WHITE) { mirror = 0.02 + 0.2 * edge; rough = 0.1; }
    if (wet > 0.0) {
        float m = clamp((wet - 0.3) * 2.2, 0.0, 1.0) * (0.12 + 0.82 * edge);
        if (m > mirror) { mirror = m; rough = 0.003; }
        albedo *= 1.0 - 0.55 * wet;
    }
    if (mirror > 0.015 && t < 120.0) {
        vec3 r = reflect(rd, nb);
        r = normalize(r + (vec3(rnd(), rnd(), rnd()) - 0.5) * rough * 2.0);
        if (dot(r, n) < 0.02) r = normalize(r + n * (0.04 - dot(r, n)));
        vec3 seen = uRays == 1 ? radiance(from, r, 130.0, false) : sky(r, false);
        vec3 metal = mat == METAL ? vec3(0.75, 0.82, 0.92) : vec3(1.0);
        extra += seen * mirror * metal * tint;
        albedo *= 1.0 - mirror;
    }
    /* блик солнца */
    if (sun > 0.0) {
        float gloss = mat == WATER || wet > 0.5 ? 400.0 : mat == METAL || mat == TILE || mat == BLACK ? 60.0 : 0.0;
        if (gloss > 0.0) extra += SUN_LIGHT * pow(max(dot(reflect(rd, nb), uSun), 0.0), gloss) * (gloss > 100.0 ? 2.5 : 0.35) * tint;
    }

    oLight = vec4(light, t);
    oAlbedo = vec4(sqrt(albedo), face_id / 8.0);
    oExtra = vec4(extra, 1.0);
}
