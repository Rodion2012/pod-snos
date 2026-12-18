out vec4 oColor;
uniform sampler2D uColor, uGlow, uWide, uHud;
uniform vec2 uScreen, uRes;
uniform vec3 uSunPos;  /* солнце на экране (0..1) и сила лучей */
uniform float uExposure;
uniform float uBlur;     /* размытый фон под меню */
uniform vec3 uAnalog;    /* вид с борта: сила эффекта, помехи, время */
float hash(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))); }
vec3 aces(vec3 x) { return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0); }
void main() {
    vec2 uv = gl_FragCoord.xy / uScreen, px = 1.0 / uRes;
    vec2 uv_screen = uv;
    float an = uAnalog.x, noise = uAnalog.y;
    float outside = 0.0;
    if (an > 0.001) {
        /* линза камеры: бочкообразное искажение и дрожание строк при плохом приёме */
        vec2 q = (uv - 0.5) * vec2(uScreen.x / uScreen.y, 1.0);
        float r2 = dot(q, q);
        q *= 1.0 - 0.11 * an * r2;
        uv = q / vec2(uScreen.x / uScreen.y, 1.0) + 0.5;
        float rowid = floor(uv.y * 48.0), tick = floor(uAnalog.z * 11.0);
        float band = hash(vec2(rowid, tick));
        if (band > 1.0 - noise * 0.45) uv.x += (hash(vec2(rowid + 9.0, tick)) - 0.5) * 0.07 * noise;
        outside = step(0.0, -min(min(uv.x, uv.y), min(1.0 - uv.x, 1.0 - uv.y)));
        uv = clamp(uv, 0.0005, 0.9995);
    }
    vec3 c = texture(uColor, uv).rgb;
    if (an > 0.001 && uBlur < 0.5) { /* цветная кайма к краям */
        vec2 o = (uv - 0.5) * 0.006 * an * (1.0 + 2.0 * noise);
        c = vec3(texture(uColor, uv + o).r, c.g, texture(uColor, uv - o).b);
    }
    if (uBlur > 0.5) {
        c = vec3(0.0);
        for (int i = 0; i < 24; i++) {
            float a = float(i) * 2.39996, r = sqrt((float(i) + 0.5) / 24.0) * 0.022;
            c += texture(uColor, uv + vec2(cos(a) * r * uScreen.y / uScreen.x, sin(a) * r)).rgb;
        }
        c /= 24.0;
    }
    vec3 around = (texture(uColor, uv + vec2(px.x, 0.0)).rgb + texture(uColor, uv - vec2(px.x, 0.0)).rgb
                 + texture(uColor, uv + vec2(0.0, px.y)).rgb + texture(uColor, uv - vec2(0.0, px.y)).rgb) * 0.25;
    if (uBlur < 0.5) c = max(c + clamp(c - around, -0.35 * c, 0.35 * c) * 0.6, 0.0);
    c += texture(uGlow, uv).rgb * 0.16 + texture(uWide, uv).rgb * 0.2;
    /* солнечные лучи: тянем свет неба к положению солнца */
    if (uSunPos.z > 0.001) {
        vec2 step_ = (uSunPos.xy - uv) / 24.0;
        float jitter = hash(gl_FragCoord.xy), sum = 0.0, w = 1.0;
        vec2 q = uv + step_ * jitter;
        for (int i = 0; i < 24; i++) {
            if (q.x > 0.0 && q.y > 0.0 && q.x < 1.0 && q.y < 1.0) sum += w * step(20000.0, texture(uColor, q).a);
            q += step_;
            w *= 0.93;
        }
        vec2 d = (uv - uSunPos.xy) * vec2(uScreen.x / uScreen.y, 1.0);
        c += vec3(1.0, 0.74, 0.45) * sum / 12.0 * uSunPos.z * exp(-dot(d, d) * 2.2) * 0.5;
    }
    c = aces(c * uExposure);
    c = pow(c, vec3(1.0 / 2.2));
    float l = dot(c, vec3(0.3, 0.6, 0.1));
    c = mix(vec3(l), c, 1.08);
    vec2 v = uv - 0.5;
    c *= 1.0 - 0.38 * dot(v, v);
    c += (hash(gl_FragCoord.xy + 17.0) - 0.5) / 255.0;
    if (an > 0.001) {
        /* аналоговая картинка: строки, зерно, приглушённые цвета и снег, когда сигнал уходит */
        float scan = 0.955 + 0.045 * sin(gl_FragCoord.y * 3.14159 * 0.75);
        float grain = hash(gl_FragCoord.xy + floor(uAnalog.z * 60.0) * 7.31) - 0.5;
        float lum = dot(c, vec3(0.3, 0.6, 0.1));
        c = mix(c, vec3(lum), 0.18 * an + 0.6 * noise);
        c = c * mix(1.0, scan, an) + grain * (0.035 * an + 0.7 * noise * noise);
        c *= 1.0 - 0.5 * an * dot(v, v);
        c = mix(c, vec3(hash(gl_FragCoord.xy + floor(uAnalog.z * 60.0)) * 0.9), smoothstep(0.82, 1.0, noise));
        c *= 1.0 - outside;
    }
    vec4 hud = texture(uHud, vec2(uv_screen.x, 1.0 - uv_screen.y));
    oColor = vec4(c * (1.0 - hud.a) + hud.rgb, 1.0);
}
