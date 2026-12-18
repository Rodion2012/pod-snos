/* накопление освещения по кадрам */
layout(location = 0) out vec4 oLight;
layout(location = 1) out vec4 oMeta;
uniform sampler2D uLight, uAlbedo, uHist, uMeta;
uniform int uValid;
void main() {
    ivec2 c = ivec2(gl_FragCoord.xy);
    vec4 cur = texelFetch(uLight, c, 0);
    float face = texelFetch(uAlbedo, c, 0).a;
    int id = int(face * 8.0 + 0.5);
    vec3 sum = vec3(0.0);
    float total = 0.0, len = 0.0;
    if (uValid == 1 && id > 0) {
        int axis = min((id - 1) / 2, 2);
        vec3 p = uCam + ray_at(gl_FragCoord.xy + uJitter, uF, uR, uU) * cur.a;
        vec2 was = previous_pixel(p - uPrevCam) - uPrevJitter - 0.5;
        ivec2 i = ivec2(floor(was));
        vec2 f = was - vec2(i);
        for (int k = 0; k < 4; k++) {
            ivec2 o = ivec2(k & 1, k >> 1), s = i + o;
            if (s.x < 0 || s.y < 0 || s.x >= int(uRes.x) || s.y >= int(uRes.y)) continue;
            vec4 m = texelFetch(uMeta, s, 0);
            if (int(m.g * 8.0 + 0.5) != id) continue;
            vec4 h = texelFetch(uHist, s, 0);
            vec3 q = uPrevCam + ray_at(vec2(s) + 0.5 + uPrevJitter, uPF, uPR, uPU) * h.a;
            if (id == 7) {
                if (distance(p, q) > 0.12 + cur.a * 0.004) continue;
            } else if (abs(q[axis] - p[axis]) > 0.12 + cur.a * 0.002 || distance(p, q) > 0.5 + cur.a * 0.02) continue;
            float w = (o.x == 1 ? f.x : 1.0 - f.x) * (o.y == 1 ? f.y : 1.0 - f.y) + 0.001;
            sum += h.rgb * w;
            len += m.r * w;
            total += w;
        }
    }
    float n = 1.0;
    vec3 light = cur.rgb;
    if (total > 0.0) {
        n = min(len / total * 32.0 + 1.0, 32.0);
        light = mix(sum / total, cur.rgb, max(1.0 / n, 0.07));
    }
    oLight = vec4(light, cur.a);
    oMeta = vec4(n / 32.0, face, 0.0, 1.0);
}
