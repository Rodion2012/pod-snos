/* сглаживание краёв: смешиваем с прошлым кадром */
out vec4 oColor;
uniform sampler2D uColor, uHist;
uniform int uValid;
vec3 squash(vec3 c) { return c / (1.0 + max(c.r, max(c.g, c.b))); }
vec3 unsquash(vec3 c) { return c / max(1.0 - max(c.r, max(c.g, c.b)), 0.001); }
void main() {
    ivec2 c = ivec2(gl_FragCoord.xy);
    vec4 cur = texelFetch(uColor, c, 0);
    vec3 here = squash(cur.rgb), mean = vec3(0.0), sq = vec3(0.0);
    for (int y = -1; y <= 1; y++)
        for (int x = -1; x <= 1; x++) {
            vec3 s = squash(texelFetch(uColor, clamp(c + ivec2(x, y), ivec2(0), ivec2(uRes) - 1), 0).rgb);
            mean += s;
            sq += s * s;
        }
    mean /= 9.0;
    vec3 dev = sqrt(max(sq / 9.0 - mean * mean, 0.0));
    vec3 result = here;
    if (uValid == 1) {
        float t = min(cur.a, 2000.0);
        vec3 p = uCam + ray_at(gl_FragCoord.xy, uF, uR, uU) * t;
        vec2 was = previous_pixel(p - uPrevCam);
        if (was.x > 0.0 && was.y > 0.0 && was.x < uRes.x && was.y < uRes.y) {
            vec3 old = squash(texture(uHist, was / uRes).rgb);
            old = clamp(old, mean - dev * 1.25, mean + dev * 1.25);
            float moved = clamp(length(was - gl_FragCoord.xy) / 20.0, 0.0, 1.0);
            result = mix(old, here, mix(0.11, 0.3, moved));
        }
    }
    oColor = vec4(unsquash(result), cur.a);
}
