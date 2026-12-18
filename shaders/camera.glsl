uniform vec3 uCam, uF, uR, uU, uPrevCam, uPF, uPR, uPU;
uniform vec2 uRes, uJitter, uPrevJitter;
vec3 ray_at(vec2 pix, vec3 f, vec3 r, vec3 u) {
    vec2 ndc = pix / uRes * 2.0 - 1.0;
    return normalize(f + r * ndc.x * FOV * uRes.x / uRes.y + u * ndc.y * FOV);
}
/* где точка была на прошлом кадре, в пикселях прошлого кадра */
vec2 previous_pixel(vec3 v) {
    float z = dot(v, uPF);
    if (z < 0.1) return vec2(-100.0);
    vec2 ndc = vec2(dot(v, uPR) / (z * FOV * uRes.x / uRes.y), dot(v, uPU) / (z * FOV));
    return (ndc * 0.5 + 0.5) * uRes;
}
