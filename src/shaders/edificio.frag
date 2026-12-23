#version 100
precision highp float;
varying vec2 uv;      // posicion en la fachada, en unidades del mundo
varying vec4 color;   // neon de la torre
varying vec4 datos;   // ancho, alto, primera ventana, tipo (cara + 10*estado)
varying vec3 pos;
uniform sampler2D Panel;  // un texel por archivo: color + (clase, brillo)
uniform vec4 PanelDim;
uniform vec4 Ojo;     // posicion, tiempo
uniform vec4 Niebla;  // color, densidad
uniform vec4 Sel;     // torre elegida, torre bajo el raton, ventana elegida, ventana bajo el raton
uniform vec4 Varios;  // angulo de pixel, espejo, graves y agudos de la cancion que suena (0..1)

float azar(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

// Dibujito animado segun el tipo de archivo. g en 0..1, y hacia abajo.
float dibujo(float c, vec2 g, float h, float t) {
    if (c < 1.5) { // carpeta: portal que se hunde
        vec2 q = abs(g - 0.5) * 2.0;
        return step(0.55, fract(max(q.x, q.y) * 2.5 + t * 0.6));
    } else if (c < 2.5) { // texto
        float l = g.y * 5.0;
        return step(g.x, 0.45 + 0.5 * azar(vec2(floor(l), h))) * step(0.45, fract(l));
    } else if (c < 3.5) { // codigo que corre
        float l = g.y * 5.0 + floor(t * 1.5 + h * 9.0);
        float a = azar(vec2(floor(l), h));
        float sangria = floor(a * 4.0) * 0.12;
        return step(sangria, g.x) * step(g.x, sangria + 0.2 + 0.4 * fract(a * 7.0)) * step(0.45, fract(l));
    } else if (c < 4.5) { // imagen: montes y sol
        float m = 0.35 + 0.2 * sin(g.x * 7.0 + h * 6.0) + 0.1 * sin(g.x * 17.0 + h * 20.0);
        float sol = step(distance(g * vec2(2.6, 1.0), vec2(0.6 + 1.4 * h, 0.28)), 0.17);
        return max(step(1.0 - g.y, m) * 0.7, sol);
    } else if (c < 5.5) { // audio: ecualizador
        float b = floor(g.x * 12.0);
        float a = 0.15 + 0.8 * abs(sin(t * (1.5 + 3.0 * azar(vec2(b, h))) + b));
        return step(1.0 - g.y, a) * step(0.3, fract(g.x * 12.0));
    } else if (c < 6.5) { // video: pelicula
        float p = step(0.4, fract(g.x * 9.0 - t)) * step(0.36, abs(g.y - 0.5));
        vec2 q = g - vec2(0.43, 0.5);
        return max(p, step(0.0, q.x) * step(abs(q.y), 0.24 - q.x * 1.6));
    } else if (c < 7.5) { // comprimido
        return mod(floor(g.x * 12.0) + floor(g.y * 5.0), 2.0) * step(abs(g.x - 0.5), 0.17)
             + 0.35 * step(0.17, abs(g.x - 0.5));
    } else if (c < 8.5) { // ejecutable: bits
        return step(0.55, azar(floor(g * vec2(16.0, 5.0)) + floor(t * 2.0 + h * 5.0) * 0.137 + h));
    } else if (c < 9.5) { // datos: tabla
        vec2 q = fract(g * vec2(6.0, 4.0));
        return max(step(0.88, q.x), step(0.78, q.y)) + 0.5 * step(0.7, azar(floor(g * vec2(6.0, 4.0)) + h));
    } else if (c < 10.5) { // otro
        return 0.5 * step(0.6, fract((g.x * 2.0 + g.y) * 4.0));
    } else if (c < 11.5) { // enlace: flechas
        return step(0.6, fract(g.x * 4.0 - abs(g.y - 0.5) * 1.4 - t * 0.7));
    } else if (c < 12.5) { // roto: aspa
        vec2 q = abs(g - 0.5);
        return step(abs(q.x - q.y), 0.1);
    }
    return step(0.8, fract(g.y * 5.0 + t));
}

void main() {
    float W = datos.x, H = datos.y, ini = floor(datos.z + 0.5);
    float tipo = floor(datos.w + 0.5);
    float estado = floor(tipo / 10.0);   // 0 normal, 1 bloqueada, 2 enlace, 3 central
    float cara = mod(tipo, 10.0);        // 0..3 fachadas, 4 azotea
    float t = Ojo.w;
    vec3 v = Ojo.xyz - pos;
    float dist = length(v);
    v /= dist;

    // Tamano de un pixel proyectado sobre la fachada, para suavizar sin derivadas.
    float px = dist * Varios.x;
    float nv = cara > 3.5 ? abs(v.y) : (mod(cara, 2.0) < 0.5 ? abs(v.z) : abs(v.x));
    vec2 fw = vec2(px / max(nv, 0.06), px / max(sqrt(max(1.0 - v.y * v.y, 0.0)), 0.06));
    float f1 = max(fw.x, fw.y);

    bool elegida = abs(ini - Sel.x) < 0.5;
    bool bajo = abs(ini - Sel.y) < 0.5;
    vec3 neon = color.rgb;
    float brillo_borde = 1.0 + (bajo ? 0.6 : 0.0) + (elegida ? 0.8 + 0.5 * sin(t * 5.0) : 0.0);

    // Con musica la ciudad late: las aristas con los graves y cada torre hace
    // de medidor, unas de graves y otras de agudos.
    float suena = min((Varios.z + Varios.w) * 4.0, 1.0);
    brillo_borde *= 1.0 + 1.8 * Varios.z * Varios.z;
    float nivel = mix(Varios.z, Varios.w, color.a) * (0.75 + 0.5 * fract(color.a * 7.3));

    vec3 c;
    if (cara > 3.5) {
        vec2 m = min(uv, vec2(W) - uv);
        float borde = min(m.x, m.y);
        c = neon * 0.05;
        c += neon * smoothstep(0.09 + f1, 0.0, borde) * brillo_borde;
        c += neon * 0.35 * smoothstep(0.04 + f1, 0.0, abs(borde - 0.9));
        float rad = length(uv - W * 0.5);
        c += neon * 0.5 * smoothstep(0.05 + f1, 0.0, abs(rad - W * 0.2));
    } else {
        float y = uv.y;
        // Cuerpo: cristal oscuro, con resplandor de la calle abajo.
        c = neon * (0.035 + 0.16 * exp(-y * 0.22));
        // Pulso de datos que sube por la fachada.
        float pulso = fract(y * 0.018 - t * 0.12 + color.a);
        c += neon * 0.16 * smoothstep(0.93, 1.0, pulso);

        // Cabecera con el nombre y aristas de neon.
        float yc = H - 2.4;
        c += neon * suena * 0.22 * nivel * smoothstep(-0.1, 0.1, nivel * yc - y);
        float mx = min(uv.x, W - uv.x);
        if (y > yc) c = mix(c, neon * 0.10, 0.7);
        c += neon * brillo_borde * (smoothstep(0.07 + fw.x, 0.0, mx) + smoothstep(0.07 + fw.y, 0.0, H - y));
        c += neon * 0.8 * smoothstep(0.04 + fw.y, 0.0, abs(y - yc));

        float cols = floor((W - 0.8) / 2.0 + 0.5);
        float filas = floor((H - 3.4) / 1.2 + 0.5);
        vec2 q = vec2((uv.x - 0.4) / 2.0, (yc - y) / 1.2);
        if (estado > 0.5 && estado < 1.5) {
            // Acceso denegado: cinta de peligro.
            float r = fract((uv.x + y) * 0.25 - t * 0.25);
            if (y < yc) c += neon * 0.45 * smoothstep(0.5 - fw.x, 0.5 + fw.x, r) * smoothstep(1.5, 0.0, abs(y - yc * 0.5) - 0.2);
        } else if (q.x >= 0.0 && q.y >= 0.0 && q.x < cols && q.y < filas) {
            vec2 id = floor(q), f = fract(q);
            float idx = ini + id.y * 4.0 * cols + cara * cols + id.x;
            vec2 tx = (vec2(mod(idx, PanelDim.x), floor(idx / PanelDim.x)) + 0.5) / PanelDim.xy;
            vec4 d = texture2D(Panel, tx);
            vec2 mm = min(f, 1.0 - f) * vec2(2.0, 1.2);
            float dentro = min(smoothstep(0.08 - fw.x, 0.08 + fw.x, mm.x), smoothstep(0.08 - fw.y, 0.08 + fw.y, mm.y));
            float marco = dentro * (1.0 - min(smoothstep(0.10, 0.13 + fw.x, mm.x), smoothstep(0.10, 0.13 + fw.y, mm.y)));
            float a = floor(d.a * 255.0 + 0.5);
            if (a < 0.5) {
                c += neon * 0.05 * marco;
            } else {
                float clase = floor(a / 16.0);
                float luz = mod(a, 16.0) / 15.0;
                float h = azar(vec2(idx * 0.0131, idx * 0.0077));
                vec2 g = clamp((f * vec2(2.0, 1.2) - 0.16) / vec2(1.68, 0.88), 0.0, 1.0);
                float cerca = 1.0 - smoothstep(0.02, 0.10, f1);
                float relleno = 0.10 + 0.75 * luz * luz + 0.12 * (1.0 - f.y);
                float arriba = step(g.y, 0.5);
                float detalle = mix(0.07, 0.16 + 0.75 * dibujo(clase, vec2(g.x, g.y * 2.0), h, t), arriba);
                float parpadeo = 1.0 - 0.6 * step(0.985, azar(vec2(h, floor(t * 3.0))));
                float medidor = mix(1.0, 0.5 + 1.25 * step((yc - id.y * 1.2) / yc, nivel), suena);
                vec3 vent = d.rgb * medidor * mix(relleno * parpadeo, detalle * (0.55 + 0.45 * luz), cerca);
                c = mix(c, vent, dentro) + d.rgb * marco * 0.45;
                if (abs(idx - Sel.w) < 0.5) c += d.rgb * (0.12 * dentro + marco * 0.9);
                if (abs(idx - Sel.z) < 0.5) c += vec3(1.0) * marco * (1.1 + 0.7 * sin(t * 6.0)) + d.rgb * 0.10 * dentro;
            }
        }
    }
    float nieb = 1.0 - exp(-pow(dist * Niebla.w, 1.6));
    c = mix(c, Niebla.rgb, clamp(nieb, 0.0, 1.0));
    if (Varios.y < 0.0) c = mix(Niebla.rgb * 0.5, c, 0.75 * exp(pos.y * 0.035));
    gl_FragColor = vec4(c, 1.0);
}
