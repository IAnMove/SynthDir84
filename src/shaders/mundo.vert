#version 100
precision highp float;
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec2 uv;
varying vec4 color;
varying vec4 datos;
varying vec3 pos;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec4 Varios; // angulo de un pixel, espejo (1 / -1), -, -
uniform vec4 Hoyo;   // agujero negro: posicion, cuanto ha tragado ya (0..1)
uniform vec4 Nace;   // 1/alcance del agujero, cuanto se ha levantado la ciudad (0..1), 1/radio de la ciudad

void main() {
    vec3 p = position;
    if (Nace.y < 1.0) {
        // Al llegar, los edificios brotan del suelo desde el centro hacia fuera.
        float n = clamp(Nace.y * 2.0 - min(length(p.xz) * Nace.z, 1.0), 0.0, 1.0);
        p.y *= n * n * (3.0 - 2.0 * n);
    }
    if (Hoyo.w > 0.0) {
        // Lo que esta mas cerca del agujero cae antes: todo se estira y gira.
        vec3 h = Hoyo.xyz - p;
        float e = clamp(Hoyo.w * 2.1 - length(h) * Nace.x, 0.0, 1.0);
        e = e * e * (3.0 - 2.0 * e);
        float a = e * e * 2.4, s = sin(a), c = cos(a);
        h = vec3(h.x * c - h.z * s, h.y, h.x * s + h.z * c);
        p = Hoyo.xyz - h * (1.0 - e);
    }
    p.y *= Varios.y;
    pos = p;
    uv = texcoord;
    color = color0 / 255.0;
    datos = normal;
    gl_Position = Projection * Model * vec4(p, 1.0);
}
