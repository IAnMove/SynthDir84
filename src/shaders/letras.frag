#version 100
precision highp float;
varying vec2 uv;
varying vec4 color;
varying vec4 datos;
varying vec3 pos;
uniform sampler2D Texture;
uniform vec4 Ojo;
uniform vec4 Niebla;
void main() {
    float a = texture2D(Texture, uv).a * color.a;
    if (a < 0.08) discard;
    float dist = length(Ojo.xyz - pos);
    a *= exp(-pow(dist * Niebla.w, 1.6));
    gl_FragColor = vec4(color.rgb, a);
}
