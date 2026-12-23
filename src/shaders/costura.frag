#version 100
precision highp float;
// Une dos imagenes durante un salto: la ciudad que dejamos y la que se abre.
varying vec2 uv;
uniform sampler2D Fuera;   // lo que dejamos atras
uniform sampler2D Dentro;  // lo que hay al otro lado
uniform vec4 Boca;   // centro, radio (en alturas de pantalla), aspecto
uniform vec4 Modo;   // 0 portal, 1 agujero tragando, 2 salida del agujero; tiempo; avance (0..1)
uniform vec4 Neon1;
uniform vec4 Neon2;

float azar(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float ruido(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(azar(i), azar(i + vec2(1.0, 0.0)), f.x),
               mix(azar(i + vec2(0.0, 1.0)), azar(i + vec2(1.0, 1.0)), f.x), f.y);
}

// Fuera de la pantalla no hay nada: la doblamos sobre si misma.
vec2 espejo(vec2 p) { return 1.0 - abs(1.0 - mod(p, 2.0)); }

vec2 rota(vec2 q, float a) {
    float s = sin(a), c = cos(a);
    return vec2(q.x * c - q.y * s, q.x * s + q.y * c);
}

// Distancia al borde del portal, medio rectangulo medio llamarada.
float boca(vec2 q, float t) {
    vec2 a = abs(q) * vec2(0.78, 1.0);
    a *= a;
    float m = sqrt(sqrt(a.x * a.x + a.y * a.y));
    return m - Boca.z * (0.86 + 0.28 * ruido(q * 5.0 + vec2(t * 1.3, -t * 1.9)));
}

void main() {
    float t = Modo.y, k = Modo.z, R = Boca.z;
    vec2 asp = vec2(Boca.w, 1.0);
    vec2 q = (uv - Boca.xy) * asp;
    float r = length(q) + 0.0001;
    vec2 u = q / r;
    vec3 c;
    if (Modo.x < 0.5) {
        // El borde se deshace en bloques, como una descarga a medias.
        vec2 bl = vec2(floor(58.0 * Boca.w), 58.0);
        vec2 b = floor(uv * bl);
        float azul = azar(b + floor(t * 18.0) * 0.37) - 0.5;
        float d = boca(((b + 0.5) / bl - Boca.xy) * asp, t) + azul * 0.10 * min(R * 2.5, 1.0);
        float fino = boca(q, t);
        if (d < 0.0) {
            // Al otro lado: algo mas cerca de lo normal, y con el color corrido.
            vec2 s = (uv - Boca.xy) * mix(0.55, 1.0, smoothstep(0.0, 1.0, k)) + Boca.xy;
            float ca = 0.012 * exp(fino * 9.0) / Boca.w;
            c = vec3(texture2D(Dentro, s + vec2(ca, 0.0)).r, texture2D(Dentro, s).g, texture2D(Dentro, s - vec2(ca, 0.0)).b);
        } else {
            // A este lado todo se inclina hacia la boca.
            float tira = 0.16 * k * exp(-max(fino, 0.0) * 2.5);
            c = vec3(0.0);
            for (int i = 0; i < 6; i++) {
                float f = float(i) / 5.0;
                c += texture2D(Fuera, espejo(uv + u / asp * tira * f)).rgb;
            }
            c *= (1.0 - 0.45 * k) / 6.0;
        }
        c += Neon1.rgb * exp(-abs(fino) * 26.0) * 1.1 + vec3(1.0) * exp(-abs(fino) * 90.0) * 0.8;
        c += Neon2.rgb * step(0.0, d) * step(d, 0.05) * step(0.0, azul) * 0.8;
        gl_FragColor = vec4(c, 1.0);
        return;
    }
    vec3 calor = mix(Neon1.rgb, vec3(1.0, 0.88, 0.70), 0.5);
    if (Modo.x < 1.5) {
        // Remolino y lente: la imagen entera cae hacia el horizonte de sucesos.
        float E = R * 1.5 * min(k * 5.0, 1.0);
        vec2 s = rota(u, k * k * 4.0 * exp(-r * 1.3)) * (r - E * E / r) * (1.0 + 0.8 * k * k);
        vec2 des = u * 0.02 * k / asp;
        vec2 p = Boca.xy + s / asp;
        c = vec3(texture2D(Fuera, espejo(p + des)).r, texture2D(Fuera, espejo(p)).g, texture2D(Fuera, espejo(p - des)).b);
        c *= 1.0 - 0.55 * k;
        float entra = min(k * 5.0, 1.0);
        c += calor * entra * exp(-abs(r - R * 1.05) * 22.0) * 0.9;
        c *= mix(1.0, smoothstep(R * 0.985, R * 1.0, r), entra);
    } else {
        // Salimos por el otro lado: la ciudad nueva crece desde el fondo.
        float borde = R * (0.96 + 0.08 * ruido(u * 3.0 + t));
        vec2 s = Boca.xy + rota(u, (1.0 - k) * 2.2 * r) * r * mix(0.5, 1.0, k) / asp;
        c = r < borde ? texture2D(Dentro, espejo(s)).rgb : vec3(0.0);
        float a = atan(u.y, u.x);
        float vetas = 0.5 + 0.5 * sin(a * 5.0 + r * 14.0 - t * 5.0) * sin(a * 13.0 - r * 9.0);
        c += calor * vetas * exp(-abs(r - borde) * 7.0) * (1.0 - k) * 0.8;
        c += calor * exp(-abs(r - borde) * 34.0) * (1.0 - k * k);
    }
    gl_FragColor = vec4(c, 1.0);
}
