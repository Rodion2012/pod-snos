out vec4 oColor;
uniform sampler2D uColor;
uniform vec2 uDir, uOut;
void main() {
    vec2 uv = gl_FragCoord.xy / uOut;
    vec3 c = texture(uColor, uv).rgb * 0.227;
    c += (texture(uColor, uv + uDir * 1.385).rgb + texture(uColor, uv - uDir * 1.385).rgb) * 0.316;
    c += (texture(uColor, uv + uDir * 3.23).rgb + texture(uColor, uv - uDir * 3.23).rgb) * 0.070;
    oColor = vec4(c, 1.0);
}
