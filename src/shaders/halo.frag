#version 100
precision highp float;
varying vec2 uv;
uniform sampler2D Texture;
uniform vec4 Paso;  // desplazamiento, umbral
void main() {
    vec3 s = vec3(0.0);
    float total = 0.0;
    for (int i = -5; i <= 5; i++) {
        float w = exp(-float(i * i) / 11.0);
        vec4 c = texture2D(Texture, uv + Paso.xy * float(i));
        // Poca opacidad marca lo que no debe deslumbrar (la pantalla de cine).
        s += max(c.rgb - Paso.z, 0.0) * w * smoothstep(0.0, 0.6, c.a);
        total += w;
    }
    gl_FragColor = vec4(s / total, 1.0);
}
