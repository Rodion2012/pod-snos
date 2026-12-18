out vec4 oColor;
uniform sampler2D uScene;
uniform vec2 uRes;
in vec2 vCorner;
flat in vec4 vColor;
flat in float vKind, vDist, vSize;
float hash(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
void main() {
    float scene = texture(uScene, gl_FragCoord.xy / uRes).a;
    float a = vColor.a;
    vec3 color = vColor.rgb;
    if (vKind > 0.5) {
        float q = 1.0 - dot(vCorner, vCorner);
        if (q <= 0.0) discard;
        vec2 g = vCorner * 3.0 + vDist;
        vec2 i = floor(g), f = fract(g);
        f = f * f * (3.0 - 2.0 * f);
        float n = mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
        a *= smoothstep(0.0, 0.7, q * (0.45 + n)) * clamp((scene - vDist + vSize) / vSize, 0.0, 1.0);
        color *= 1.0 - (vCorner.x - vCorner.y) * 0.18;
    } else {
        if (scene < vDist - 0.6) discard;
        color *= vCorner.x + vCorner.y > 0.3 ? 0.55 : vCorner.y > 0.2 ? 1.25 : 1.0;
    }
    oColor = vec4(color * a, a);
}
