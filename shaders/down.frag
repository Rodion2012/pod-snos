/* уменьшенная копия ярких мест для свечения */
out vec4 oColor;
uniform sampler2D uColor;
uniform vec2 uTexel;
uniform float uCut;
uniform vec2 uOut;
void main() {
    vec2 uv = gl_FragCoord.xy / uOut;
    vec3 c = vec3(0.0);
    for (int k = 0; k < 4; k++)
        c += texture(uColor, uv + uTexel * (vec2(float(k & 1), float(k >> 1)) * 2.0 - 1.0)).rgb;
    c *= 0.25;
    float l = max(c.r, max(c.g, c.b));
    c *= max(l - uCut, 0.0) / max(l, 0.001);
    oColor = vec4(min(c, vec3(8.0)), 1.0);
}
