#version 100
precision highp float;
varying vec2 uv;
uniform sampler2D Escena;
uniform sampler2D Halo;
uniform sampler2D Rotulos;
uniform vec4 Pantalla; // ancho, alto, tiempo, curvatura (0 = CRT apagado)
uniform vec4 Efecto;   // interferencia, fogonazo, -, -
uniform vec4 Tinte;    // rgb, monocromo

float azar(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }

void main() {
    float crt = step(0.0001, Pantalla.w);
    float t = Pantalla.z;
    vec2 c = uv * 2.0 - 1.0;
    c *= 1.0 + Pantalla.w * c.yx * c.yx;   // misma formula que en render.rs
    vec2 p = c * 0.5 + 0.5;
    vec2 ab = abs(c);
    float marco = smoothstep(1.0, 0.996, max(ab.x, ab.y));

    // Interferencia: bandas desplazadas.
    float g = Efecto.x;
    float banda = floor(p.y * 28.0);
    float salto = (azar(vec2(banda, floor(t * 24.0))) - 0.5) * step(1.0 - g * 0.75, azar(vec2(banda * 1.7, floor(t * 18.0))));
    p.x += salto * 0.22 * g;

    float ca = (0.0006 + 0.0010 * dot(c, c)) * crt + 0.010 * g;
    vec3 e;
    e.r = texture2D(Escena, p + vec2(ca, 0.0)).r;
    e.g = texture2D(Escena, p).g;
    e.b = texture2D(Escena, p - vec2(ca, 0.0)).b;
    e += texture2D(Halo, p).rgb * 1.15;

    vec4 h = texture2D(Rotulos, p);
    e = e * (1.0 - clamp(h.a, 0.0, 1.0)) + h.rgb;
    e += Tinte.rgb * Efecto.y;

    // Fosforo monocromo.
    float l = dot(e, vec3(0.35, 0.5, 0.25));
    e = mix(e, Tinte.rgb * l * 1.35 + vec3(1.0) * max(l - 0.85, 0.0) * 0.6, Tinte.w);

    if (crt > 0.5) {
        e *= 0.90 + 0.10 * sin(uv.y * Pantalla.y * 2.0944);
        e *= 0.985 + 0.015 * sin(t * 90.0);
        e *= 1.0 - 0.22 * dot(c, c) * 0.5;
        e += (azar(uv * Pantalla.xy + fract(t) * 91.0) - 0.5) * 0.022;
        e *= 1.06;
        e *= marco;
    }
    gl_FragColor = vec4(e, 1.0);
}
