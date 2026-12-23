#version 100
precision highp float;
// Pantalla gigante: marco de neon y, dentro, la imagen con su acabado.
varying vec2 uv;      // posicion desde el centro, en unidades del mundo
varying vec3 pos;
uniform sampler2D Foto;
uniform vec4 Cine;    // estilo (0 VHS, 1 8 bits, 2 limpio), nieve, tiempo, sentido del rebobinado
uniform vec4 Medida;  // medio ancho y medio alto totales, apertura en x e y (0..1)
uniform vec4 Ojo;
uniform vec4 Niebla;
uniform vec4 Varios;
uniform vec4 Neon1;
uniform vec4 Neon2;

float azar(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

vec3 foto(vec2 p) {
    vec4 c = texture2D(Foto, clamp(p, 0.001, 0.999));
    // Lo transparente deja ver un tablero, como en los programas de dibujo.
    float t = mod(floor(p.x * 32.0) + floor(p.y * 32.0 * Medida.y / Medida.x), 2.0);
    return mix(vec3(0.10 + 0.06 * t), c.rgb, c.a);
}

vec3 vhs(vec2 p, float t) {
    float linea = floor(p.y * 240.0);
    // Temblor de cada linea y arruga que sube por la cinta.
    float arruga = smoothstep(0.045, 0.0, abs(p.y - 1.15 + 1.3 * fract(t * 0.061)));
    float x = (azar(vec2(linea, floor(t * 30.0))) - 0.5) * (0.0011 + 0.030 * arruga);
    x += sin(p.y * 9.0 + t * 1.7) * 0.0007;
    // El cabezal pierde la imagen en las ultimas lineas.
    float pie = smoothstep(0.984, 1.0, p.y);
    x += pie * (0.05 + 0.05 * azar(vec2(linea, floor(t * 24.0))));
    p.x += x;
    // La cinta guarda bien la luz, pero el color corrido y emborronado.
    float y = dot(foto(p), vec3(0.299, 0.587, 0.114));
    float filo = y - dot(foto(p - vec2(0.0022, 0.0)), vec3(0.299, 0.587, 0.114));
    vec3 c = vec3(0.0);
    for (int i = 0; i < 6; i++) c += foto(p + vec2(0.0045 * float(i) - 0.008, 0.0));
    c /= 6.0;
    c += y - dot(c, vec3(0.299, 0.587, 0.114)) + filo * 0.35;
    c = mix(vec3(y), c, 1.18);
    c = c * 0.95 + 0.025;
    float g = azar(vec2(floor(p.x * 420.0), linea) + fract(t) * 37.0);
    c += (g - 0.5) * 0.055;
    c += arruga * step(0.90, g) * 0.55;
    return c + pie * (g - 0.3) * 0.4;
}

float bayer(vec2 p) {
    p = mod(p, 4.0);
    vec2 a = mod(p, 2.0), b = floor(p / 2.0);
    float x = a.x * 2.0 + a.y * 3.0 - 4.0 * a.x * a.y; // matriz 2x2: 0 3 / 2 1
    float y = b.x * 2.0 + b.y * 3.0 - 4.0 * b.x * b.y;
    return (x * 4.0 + y + 0.5) / 16.0;
}

vec3 ochobits(vec2 p) {
    // 144 lineas y 64 colores, con tramado.
    vec2 n = vec2(floor(144.0 * Medida.x / Medida.y), 144.0);
    vec2 b = floor(p * n);
    vec3 c = vec3(0.0);
    for (int i = 0; i < 9; i++) {
        vec2 d = vec2(mod(float(i), 3.0), floor(float(i) / 3.0));
        c += foto((b + (d + 0.5) / 3.0) / n);
    }
    c = pow(c / 9.0, vec3(0.92));
    c = mix(vec3(dot(c, vec3(0.33))), c, 1.25);
    return clamp(floor(c * 3.0 + bayer(b)) / 3.0, 0.0, 1.0);
}

void main() {
    float t = Cine.z;
    vec2 M = max(Medida.xy * Medida.zw, vec2(0.004));
    vec2 a = abs(uv) - M;
    float fuera = max(a.x, a.y);              // <0 dentro de la imagen
    float dist = length(Ojo.xyz - pos);
    float px = dist * Varios.x;
    if (fuera > 0.40) discard;

    vec3 c;
    float alfa = 1.0;
    if (fuera > 0.0) {
        // Carcasa oscura con un tubo de neon alrededor.
        float r = length(max(a, 0.0));
        float d = abs(max(r, fuera) - 0.17);
        if (r > 0.40) discard;
        float lejos = smoothstep(0.40, 0.17, r);
        if (r > 0.20 && lejos * 0.55 < azar(gl_FragCoord.xy) ) discard; // resplandor por puntos
        c = vec3(0.012, 0.012, 0.03) + Neon2.rgb * 0.05;
        c = mix(c, Neon1.rgb * 0.45 * lejos, step(0.20, r));
        c += Neon1.rgb * 1.3 * smoothstep(0.03 + px, 0.0, d);
        c += vec3(1.0) * 0.55 * smoothstep(0.012 + px, 0.0, d);
    } else {
        vec2 p = vec2(uv.x / M.x, -uv.y / M.y) * 0.5 + 0.5;
        if (Cine.x < 0.5) c = vhs(p, t);
        else if (Cine.x < 1.5) c = ochobits(p);
        else c = foto(p);
        if (Cine.y > 0.01) {
            // Sin senal, o con la cinta corriendo.
            vec2 q = floor(p * vec2(260.0, 190.0));
            float n = azar(q + floor(t * 30.0) * 0.731);
            float corre = p.y * 5.0 + t * 7.0 * Cine.w;
            float franja = abs(Cine.w) * smoothstep(0.35, 0.5, abs(fract(corre) - 0.5));
            vec3 nieve = vec3(n * n * 0.55) * mix(vec3(1.0), Neon1.rgb + 0.3, 0.35);
            c = mix(c, nieve, Cine.y * mix(1.0, 0.35 + 0.65 * franja, abs(Cine.w)));
        }
        if (Cine.x < 1.5) {
            // Lineas del tubo, solo si caben: de lejos harian aguas.
            float alto = 2.0 * Medida.y / 240.0 / px;
            c *= 1.0 - 0.15 * smoothstep(2.0, 3.4, alto) * (0.5 + 0.5 * sin(p.y * 240.0 * 6.28318));
            vec2 v = p * (1.0 - p);
            c *= 0.80 + 0.20 * smoothstep(0.0, 0.028, v.x * v.y);
        }
        // Mientras se enciende es una raya blanca.
        c = mix(vec3(1.0, 1.0, 1.0), c, smoothstep(0.02, 0.75, Medida.w));
        c *= 0.94;
        alfa = 0.16; // que el halo de neon no queme la imagen
    }
    float nieb = 1.0 - exp(-pow(dist * Niebla.w, 1.6));
    c = mix(c, Niebla.rgb, clamp(nieb, 0.0, 1.0));
    if (Varios.y < 0.0) c = mix(Niebla.rgb * 0.5, c, 0.75 * exp(pos.y * 0.035));
    gl_FragColor = vec4(c, alfa);
}
