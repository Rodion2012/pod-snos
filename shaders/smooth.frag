/* сглаживание освещения в пределах одной грани (фильтр «с дырами») */
out vec4 oLight;
uniform sampler2D uLight, uAlbedo, uMeta;
uniform int uStep;
float luma(vec3 c) { return dot(c, vec3(0.3, 0.6, 0.1)); }
void main() {
    ivec2 c = ivec2(gl_FragCoord.xy);
    vec4 cur = texelFetch(uLight, c, 0);
    int id = int(texelFetch(uAlbedo, c, 0).a * 8.0 + 0.5);
    if (id == 0) { oLight = cur; return; }
    int axis = min((id - 1) / 2, 2);
    float len = texelFetch(uMeta, c, 0).r * 32.0;
    vec3 here = uCam + ray_at(gl_FragCoord.xy + uJitter, uF, uR, uU) * cur.a;
    float plane = here[axis];
    /* чем дольше копили, тем меньше размываем и тем лучше бережём края теней */
    float sharp = 0.18 + 2.2 / len;
    float lc = luma(cur.rgb);
    vec3 sum = cur.rgb * 4.0;
    float total = 4.0;
    for (int y = -1; y <= 1; y++)
        for (int x = -1; x <= 1; x++) {
            if (x == 0 && y == 0) continue;
            ivec2 s = c + ivec2(x, y) * uStep;
            if (s.x < 0 || s.y < 0 || s.x >= int(uRes.x) || s.y >= int(uRes.y)) continue;
            if (int(texelFetch(uAlbedo, s, 0).a * 8.0 + 0.5) != id) continue;
            vec4 q = texelFetch(uLight, s, 0);
            vec3 there = uCam + ray_at(vec2(s) + 0.5 + uJitter, uF, uR, uU) * q.a;
            if (id == 7) {
                if (distance(there, here) > 0.3 + cur.a * 0.02) continue;
            } else if (abs(there[axis] - plane) > 0.1 + cur.a * 0.003) continue;
            float w = float((2 - abs(x)) * (2 - abs(y))) * exp(-abs(luma(q.rgb) - lc) / (sharp * (lc + 0.15)));
            sum += q.rgb * w;
            total += w;
        }
    oLight = vec4(sum / total, cur.a);
}
