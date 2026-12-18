layout(location = 0) in vec4 aPos;    /* место и размер */
layout(location = 1) in vec4 aColor;  /* цвет и непрозрачность */
layout(location = 2) in float aKind;  /* 0 — осколок, 1 — дым */
uniform vec3 uCam, uF, uR, uU;
uniform vec2 uRes;
out vec2 vCorner;
flat out vec4 vColor;
flat out float vKind, vDist, vSize;
void main() {
    vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1)) * 2.0 - 1.0;
    vec3 v = aPos.xyz - uCam;
    float z = dot(v, uF);
    vCorner = corner;
    vColor = aColor;
    vKind = aKind;
    vDist = length(v);
    vSize = aPos.w;
    if (z < 1.2) { gl_Position = vec4(2.0, 2.0, 2.0, 1.0); return; }
    float asp = uRes.x / uRes.y;
    vec2 ndc = vec2(dot(v, uR) / (z * FOV * asp), dot(v, uU) / (z * FOV));
    float half_size = min(aPos.w / (z * FOV), 0.7);
    gl_Position = vec4(ndc + corner * vec2(half_size / asp, half_size), 0.0, 1.0);
}
