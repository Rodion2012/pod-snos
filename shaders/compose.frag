out vec4 oColor;
uniform sampler2D uLight, uAlbedo, uExtra;
uniform vec3 uSun;
uniform vec4 uFog; /* x0, z0, x1, z1: край подгруженного города, за ним всё тонет в дымке */
const float FOG_W = 24.0;
void main() {
    ivec2 c = ivec2(gl_FragCoord.xy);
    vec4 light = texelFetch(uLight, c, 0), alb = texelFetch(uAlbedo, c, 0);
    vec3 color = alb.rgb * alb.rgb * light.rgb + texelFetch(uExtra, c, 0).rgb;
    if (light.a < 20000.0) {
        /* дымка: чем дальше, тем голубее, в сторону солнца — теплее */
        vec3 rd = ray_at(gl_FragCoord.xy + uJitter, uF, uR, uU);
        float fog = 1.0 - exp(-max(light.a - 60.0, 0.0) / 800.0);
        vec3 haze = mix(vec3(0.36, 0.50, 0.66), vec3(0.95, 0.72, 0.48), pow(max(dot(rd, uSun), 0.0), 6.0));
        color = mix(color, haze, min(fog, 0.75));
        vec3 p = uCam + rd * light.a;
        float e = min(min(p.x - uFog.x, uFog.z - p.x), min(p.z - uFog.y, uFog.w - p.z));
        color = mix(color, haze, 1.0 - smoothstep(0.0, FOG_W, e));
    }
    oColor = vec4(color, light.a);
}
