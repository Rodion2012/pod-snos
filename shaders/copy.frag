out vec4 oColor;
uniform sampler2D uColor;
void main() { oColor = texelFetch(uColor, ivec2(gl_FragCoord.xy), 0); }
