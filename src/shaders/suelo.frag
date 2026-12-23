#version 100
precision highp float;
varying vec2 uv;
varying vec4 color;
varying vec4 datos;
varying vec3 pos;
uniform vec4 Ojo;
uniform vec4 Niebla;
uniform vec4 Varios;   // angulo de pixel, espejo, paso de calle, radio de la ciudad
uniform vec4 Neon1;
uniform vec4 Neon2;
uniform vec4 Hoyo;     // agujero negro: posicion, cuanto ha tragado ya
uniform vec4 Dim;      // -, variante de la trama

float azar(float n) { return fract(sin(n * 12.9898) * 43758.5453); }

float linea(float d, float ancho, float fw) {
    // Al alejarse, la linea se apaga en vez de hacer dientes de sierra.
    return smoothstep(ancho + fw, ancho - fw * 0.5, abs(d)) * min(1.0, 3.0 * ancho / (fw + ancho));
}

// Paquetes de luz circulando por una calle: s a lo largo, d al eje.
float trafico(float s, float d, float n, float t, float fw) {
    float total = 0.0;
    for (int i = 0; i < 2; i++) {
        float sent = i == 0 ? 1.0 : -1.0;
        float carril = d - sent * 0.9;
        float vel = 0.10 + 0.22 * azar(n + float(i) * 17.0);
        float f = fract(sent * s / 63.0 - t * vel + azar(n * 3.1 + float(i)));
        total += pow(f, 14.0) * smoothstep(0.13 + fw, 0.0, abs(carril));
    }
    return total;
}

// Dibujo fino del suelo: distinto en cada dimension.
float trama(vec2 p, vec2 fw) {
    float f = max(fw.x, fw.y);
    if (Dim.y < 0.5) {
        vec2 m = (fract(p / 2.1 + 0.5) - 0.5) * 2.1;
        return max(linea(m.x, 0.015, fw.x), linea(m.y, 0.015, fw.y));
    } else if (Dim.y < 1.5) { // rombos
        vec2 q = vec2(p.x + p.y, p.x - p.y) * 0.7071;
        vec2 m = (fract(q / 2.625 + 0.5) - 0.5) * 2.625;
        return max(linea(m.x, 0.015, f), linea(m.y, 0.015, f));
    } else if (Dim.y < 2.5) { // panal
        const vec2 S = vec2(1.0, 1.7320508);
        vec2 q = p / 2.4;
        vec2 a = mod(q, S) - S * 0.5, b = mod(q - S * 0.5, S) - S * 0.5;
        vec2 h = abs(dot(a, a) < dot(b, b) ? a : b);
        return linea((0.5 - max(h.x, dot(h, S * 0.5))) * 2.4, 0.02, f);
    }
    // Ondas alrededor de la torre central.
    float r = length(p);
    float o = max(linea((fract(r / 3.0) - 0.5) * 3.0, 0.02, f), 0.0);
    return o + 0.5 * linea((fract(r / 12.0 - Ojo.w * 0.12) - 0.5) * 12.0, 0.10, f);
}

void main() {
    float P = Varios.z, t = Ojo.w;
    vec3 v = Ojo.xyz - pos;
    float dist = length(v);
    float px = dist * Varios.x;
    float vy = max(abs(v.y) / dist, 0.02);
    vec2 dir = abs(v.xz) / max(length(v.xz), 0.001);
    // Huella del pixel en cada eje del suelo.
    vec2 fw = px * mix(vec2(1.0), vec2(1.0 / vy), dir);
    fw = min(fw, vec2(6.0));
    vec2 p = pos.xz;
    float traga = Hoyo.w * Hoyo.w;
    if (traga > 0.0) { // la cuadricula se escurre hacia el agujero
        vec2 h = p - Hoyo.xz;
        float l = length(h) + 0.01, a = traga * 5.0 * exp(-l * 0.006);
        h = vec2(h.x * cos(a) - h.y * sin(a), h.x * sin(a) + h.y * cos(a));
        p = Hoyo.xz + h * (1.0 + traga * 90.0 / l);
    }

    vec2 calle = (fract(p / P) - 0.5) * P;             // distancia al eje de la calle
    vec2 ncalle = floor(p / P);

    vec3 c = Niebla.rgb * 0.55;
    c += Neon2.rgb * 0.34 * trama(p, fw) * (1.0 - smoothstep(0.15, 0.9, max(fw.x, fw.y)));
    // Bordillos y ejes de las calles.
    float bordX = linea(abs(calle.x) - 3.6, 0.07, fw.x) * step(3.6, abs(calle.y) + fw.y);
    float bordY = linea(abs(calle.y) - 3.6, 0.07, fw.y) * step(3.6, abs(calle.x) + fw.x);
    float ciudad = 1.0 - smoothstep(Varios.w, Varios.w + 40.0, max(abs(p.x), abs(p.y)));
    c += mix(Neon2.rgb, Neon1.rgb, 0.35) * 1.25 * max(bordX, bordY);
    // Trafico.
    float tr = trafico(p.y, calle.x, ncalle.x, t, fw.x) + trafico(p.x, calle.y, ncalle.y + 91.0, t, fw.y);
    c += mix(Neon1.rgb, vec3(1.0), 0.45) * tr * 1.9 * ciudad;

    float nieb = 1.0 - exp(-pow(dist * Niebla.w, 1.6));
    c = mix(c, Niebla.rgb, clamp(nieb, 0.0, 1.0));
    c *= 1.0 - traga;
    gl_FragColor = vec4(c, mix(0.72, 1.0, clamp(nieb + traga, 0.0, 1.0)));
}
