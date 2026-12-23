#version 100
precision highp float;
varying vec2 uv;
uniform vec4 Frente;   // xyz, tiempo
uniform vec4 Derecha;  // xyz * tan(fov/2) * aspecto, tunel (0..1)
uniform vec4 Arriba;   // xyz * tan(fov/2), sol
uniform vec4 Niebla;
uniform vec4 Neon1;
uniform vec4 Neon2;
uniform vec4 Hoyo;     // direccion del agujero negro, tangente de su radio (0 = no hay)
uniform vec4 Dim;      // variante del cielo, -, -, -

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

vec3 tunel(vec2 q, float t) {
    // Pasillo de datos infinito.
    vec2 a = abs(q);
    float m = max(a.x, a.y) + 0.0001;
    float z = 0.5 / m;
    float lado = a.x > a.y ? q.y / m : q.x / m;
    float s = z * 2.0 + t * 7.0;
    float anillo = smoothstep(0.86, 0.97, fract(s));
    float carril = smoothstep(0.86, 0.98, abs(fract(lado * 4.0) - 0.5) * 2.0);
    float bloque = step(0.72, azar(vec2(floor(s * 2.0), floor(lado * 8.0) + (a.x > a.y ? 20.0 : 0.0) + sign(q.x + q.y) * 7.0)));
    vec3 c = Neon1.rgb * (anillo + 0.6 * carril) + Neon2.rgb * bloque * 0.7;
    return c * smoothstep(0.02, 0.6, m) + vec3(1.0) * exp(-m * 14.0) * 0.8;
}

// Astro iluminado de lado. s: posicion relativa en radios.
vec3 bola(vec3 c, vec2 s, vec3 tinta, float bandas) {
    float r = length(s);
    if (r > 1.0) return c + tinta * 0.10 * exp(-(r - 1.0) * 5.0);
    float luz = clamp(dot(vec3(s, sqrt(1.0 - r * r)), normalize(vec3(-0.75, 0.45, 0.4))), 0.0, 1.0);
    float b = 0.75 + 0.25 * sin(s.y * bandas + 2.0 * sin(s.x * 2.0));
    return tinta * (0.05 + luz * b);
}

// Cada dimension tiene su propio cielo.
vec3 rarezas(vec3 c, vec3 d, float az, float e, float t) {
    float v = Dim.x;
    if (v < 0.5 || e < 0.0) return c;
    if (v < 1.5) { // aurora
        float onda = sin(az * 5.0 + 1.5 * sin(az * 3.0 + t * 0.13) + t * 0.1);
        float base = 0.20 + 0.07 * onda;
        float alto = (e - base) / (0.22 + 0.06 * onda);
        float flecos = 0.6 + 0.4 * sin(az * 90.0 + 6.0 * sin(az * 11.0 + t * 0.4));
        float a = smoothstep(-0.12, 0.0, alto) * exp(-max(alto, 0.0) * 3.0) * flecos;
        return c + mix(Neon1.rgb, Neon2.rgb, clamp(alto, 0.0, 1.0)) * a * 0.38;
    } else if (v < 2.5) { // planeta con anillos
        vec2 s = vec2(az - 0.42, e - 0.36) / 0.17;
        vec2 q = vec2(s.x * 0.94 + s.y * 0.34, (s.y * 0.94 - s.x * 0.34) / 0.24);
        float r = length(q);
        float an = smoothstep(1.35, 1.42, r) * smoothstep(2.25, 2.15, r) * (0.45 + 0.4 * sin(r * 34.0));
        c = bola(c, s, mix(Neon1.rgb, Neon2.rgb, 0.35) * 0.62, 13.0);
        return q.y > 0.0 && length(s) < 1.0 ? c : c + Neon1.rgb * an * 0.42;
    } else if (v < 3.5) { // dos lunas
        c = bola(c, vec2(az - 0.46, e - 0.40) / 0.115, mix(Neon1.rgb, vec3(1.0), 0.45) * 0.8, 3.0);
        return bola(c, vec2(az - 0.17, e - 0.27) / 0.042, Neon2.rgb, 5.0);
    } else if (v < 4.5) { // nebulosa
        vec2 p = d.xz / (0.55 + e) * 2.2 + vec2(t * 0.006, 0.0);
        float n = ruido(p) * 0.5 + ruido(p * 2.3 + 7.0) * 0.3 + ruido(p * 5.1) * 0.2;
        float m = ruido(p * 1.1 + 31.0);
        return c + mix(Neon2.rgb, Neon1.rgb, m) * smoothstep(0.42, 0.85, n) * 0.55 * smoothstep(0.02, 0.35, e);
    }
    // Otra ciudad colgada boca abajo sobre nuestras cabezas.
    vec2 p = d.xz / max(e, 0.02) * 3.0 + vec2(0.0, t * 0.05);
    float lejos = exp(-length(p) * 0.13);
    vec2 g = abs(fract(p) - 0.5);
    float red = smoothstep(0.44, 0.5, max(g.x, g.y));
    vec2 w = p * 7.0;
    float luces = step(0.80, azar(floor(w))) * step(max(g.x, g.y), 0.36)
                * smoothstep(0.42, 0.25, max(abs(fract(w.x) - 0.5), abs(fract(w.y) - 0.5)));
    return c + (Neon2.rgb * red * 0.55 + Neon1.rgb * luces * 0.6) * lejos;
}

vec3 cielo(vec3 d, float t) {
    float e = d.y;
    vec3 c = mix(Niebla.rgb, vec3(0.004, 0.004, 0.018), smoothstep(0.0, 0.55, e));
    float az = atan(d.x, -d.z);
    c = rarezas(c, d, az, e, t);
    c += Neon2.rgb * 0.30 * exp(-abs(e) * 16.0);

    if (Arriba.w > 0.5) { // sol a rayas, muy de portada de casete
        vec2 s = vec2(az, e - 0.13);
        float r = length(s);
        float raya = step(0.0, sin((s.y - 0.02) * 150.0) + 0.5 + s.y * 9.0);
        vec3 sol = mix(Neon1.rgb, vec3(1.0, 0.85, 0.25), smoothstep(-0.13, 0.17, s.y));
        c = mix(c, sol, smoothstep(0.202, 0.198, r) * raya * step(0.0, e));
        c += Neon1.rgb * 0.25 * exp(-max(r - 0.2, 0.0) * 9.0);
    }
    // Megaciudad en el horizonte.
    float b = floor(az * 34.0);
    float alto = 0.012 + 0.05 * azar(vec2(b, 3.0)) * azar(vec2(b, 9.0));
    if (e > 0.0 && e < alto) {
        c = Niebla.rgb * 0.7 + Neon2.rgb * 0.05;
        vec2 w = vec2(az * 34.0 * 6.0, e * 420.0);
        c += Neon1.rgb * 0.45 * step(0.82, azar(floor(w))) * step(0.35, fract(w.x)) * step(0.35, fract(w.y));
    }
    // Estrellas.
    vec2 g = vec2(az * 60.0, e * 70.0);
    float h = azar(floor(g));
    float est = step(0.985, h) * smoothstep(0.22, 0.0, length(fract(g) - 0.5));
    return c + vec3(0.8, 0.9, 1.0) * est * smoothstep(0.08, 0.3, e) * (0.5 + 0.5 * sin(t * 2.0 + h * 900.0));
}

void main() {
    vec2 q = uv * 2.0 - 1.0;
    vec3 d = normalize(Frente.xyz + Derecha.xyz * q.x + Arriba.xyz * q.y);
    float t = Frente.w;
    if (Derecha.w > 0.5) {
        gl_FragColor = vec4(tunel(vec2(q.x * 1.6, q.y), t), 1.0);
        return;
    }
    float frente = dot(d, Hoyo.xyz);
    if (Hoyo.w <= 0.0 || frente <= 0.05) {
        gl_FragColor = vec4(cielo(d, t), 1.0);
        return;
    }
    // Agujero negro. p: posicion alrededor de el, medida en radios.
    vec3 ex = normalize(cross(Hoyo.xyz, vec3(0.0, 1.0, 0.0)));
    vec3 ey = cross(ex, Hoyo.xyz);
    vec2 p = vec2(dot(d, ex), dot(d, ey)) / (frente * Hoyo.w);
    float r = length(p) + 0.0001;
    // La luz de detras se curva: a menos de radio y medio se ve del reves.
    vec2 l = p / r * (r - 2.2 / r);
    vec3 c = r < 1.0 ? vec3(0.0) : cielo(normalize(Hoyo.xyz + (ex * l.x + ey * l.y) * Hoyo.w), t);

    vec3 calor = mix(Neon1.rgb, vec3(1.0, 0.90, 0.72), 0.45);
    // Anillo de fotones y el arco que asoma por encima.
    c += calor * (0.9 * exp(-abs(r - 1.08) * 16.0) + 0.55 * exp(-abs(r - 1.36) * 7.0) * smoothstep(-0.5, 0.9, p.y / r)) * step(1.0, r);
    // Disco de acrecion inclinado: por delante tapa el agujero, por detras no.
    vec2 k = vec2(p.x * 0.96 + p.y * 0.28, (p.y * 0.96 - p.x * 0.28) / 0.20);
    float ro = length(k);
    if (ro > 1.3 && ro < 4.6 && (k.y < 0.0 || r > 1.0)) {
        float a = atan(k.y, k.x);
        float vetas = 0.62 + 0.25 * sin(a * 3.0 + ro * 11.0 - t * 2.6) + 0.13 * sin(a * 7.0 - ro * 23.0 - t * 4.0);
        float lado = 1.0 - 0.55 * k.x / ro; // el lado que viene hacia nosotros brilla mas
        float banda = smoothstep(1.3, 1.8, ro) * pow(smoothstep(4.6, 1.7, ro), 1.7);
        vec3 disco = mix(Neon1.rgb, vec3(1.0, 0.95, 0.85), smoothstep(3.0, 1.5, ro));
        c = mix(c, disco * vetas * lado, banda);
    }
    gl_FragColor = vec4(c, 1.0);
}
