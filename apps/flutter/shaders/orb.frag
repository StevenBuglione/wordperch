#version 460 core
#include <flutter/runtime_effect.glsl>

uniform vec2 uSize;
uniform float uDrift;
uniform float uCore;
uniform float uRim;
uniform float uSpin;
uniform float uGather;
uniform float uLife;
uniform float uPaper;
uniform vec3 uFirst;
uniform vec3 uSecond;
uniform float uSmall;

out vec4 fragColor;

const float kMargin = 1.7;

const int kSteps = 11;

vec3 turned(vec3 v) {
    v.xy = mat2(0.921, 0.389, -0.389, 0.921) * v.xy;
    float reach = length(v.xz);
    float a = uSpin + 0.55 * sin(v.y * 2.4 + uDrift * 0.35) + uGather * 1.9 * (1.0 - reach);
    float c = cos(a), s = sin(a);
    v.xz = mat2(c, s, -s, c) * v.xz;
    return v;
}

float fluid(vec3 v) {
    float t = uDrift;
    v *= 1.15 / (1.0 + 0.6 * uSmall);
    v += 0.60 * sin(v.yzx * 1.45 + t * vec3(0.62, 0.51, 0.70) + vec3(0.0, 1.7, 3.9));
    v += 0.30 * sin(v.zxy * 2.40 - t * vec3(0.74, 0.88, 0.59) + vec3(2.1, 0.4, 5.2));
    v += 0.07 * sin(v.yzx * 4.30 + t * vec3(1.05, 0.83, 1.21) + vec3(4.4, 2.8, 0.9));
    return sin(v.x * 1.7 + v.y * 0.9) + sin(v.y * 1.9 - v.z * 1.3) + 0.7 * sin(v.z * 2.1 + v.x * 0.8);
}

float veil(float from, float to, float middle, float thin) {
    float a = (from - middle) * thin;
    float b = (to - middle) * thin;
    float gap = b - a;
    if (abs(gap) < 0.01) {
        float m = 0.5 * (a + b);
        return pow(1.0 + m * m, -1.5);
    }
    return (b / sqrt(1.0 + b * b) - a / sqrt(1.0 + a * a)) / gap;
}

void main() {
    vec2 p = (FlutterFragCoord().xy - 0.5 * uSize) / (0.5 * uSize.y / kMargin);
    float r = length(p);
    float pixel = 2.0 * kMargin / uSize.y;
    float inside = 1.0 - smoothstep(1.0 - 1.5 * pixel, 1.0, r);

    float red = smoothstep(0.18, 0.46, uSecond.r - max(uSecond.g, uSecond.b)) * uLife;
    vec3 pale = mix(uFirst, vec3(1.0), 0.62 - 0.06 * red);
    vec3 grey = vec3(0.46, 0.46, 0.50);
    vec3 first = mix(grey, uFirst, uLife);
    vec3 second = mix(grey * 0.8, uSecond, uLife);

    float beyond = max(r - 1.0, 0.0);
    float fade = 1.0 - smoothstep(1.12, kMargin - 0.02, r);
    float halo = exp(-beyond * 4.4 / (1.0 + 0.8 * uSmall)) * fade * (0.09 + 0.25 * uRim) * (1.0 + 0.35 * uSmall) * uLife;
    vec3 haloTint = mix(second, first, 0.5 + 0.5 * p.x);
    vec2 under = p - vec2(0.0, 0.16);
    float shade = exp(-max(length(under) - 0.93, 0.0) * 6.5) * fade * mix(0.42, 0.20, uPaper);

    vec4 around = vec4(0.0);
    around.a = shade * (1.0 - 0.6 * halo);
    around.rgb = haloTint * halo * mix(1.0, 0.55, uPaper);
    around.a = max(around.a, halo * mix(0.35, 0.75, uPaper));

    if (inside <= 0.0) {
        fragColor = around;
        return;
    }

    float z = sqrt(max(1.0 - r * r, 0.0));
    float edge = pow(1.0 - z, 2.2);
    vec3 normal = vec3(p, z);
    vec3 ray = refract(vec3(0.0, 0.0, -1.0), normal, 0.80);
    float chord = -2.0 * dot(normal, ray);
    float stride = chord / float(kSteps);
    float lit = mix(0.20, 1.0, uLife);

    vec3 deepest = second * second * 0.34;
    vec3 cool = second * 1.12;
    vec3 warm = mix(mix(first, pale, 0.22), cool, 0.34 * red);
    vec3 body = deepest * mix(0.55, 1.5, uPaper) * (0.5 + 0.5 * z);
    float before = fluid(turned(normal));
    float haze = 0.0;
    vec3 veils = vec3(0.0);
    for (int i = 1; i <= kSteps; i++) {
        vec3 at = normal + ray * stride * float(i);
        vec3 q = turned(at);
        float f = fluid(q);
        vec3 middle = at - ray * stride * 0.5;
        float deep = dot(middle, middle);
        float heart = exp(-deep * 2.6);
        float shell = smoothstep(0.30, 1.0, deep);
        float glow = 0.62 + (0.50 + 1.15 * uCore) * heart + 0.80 * uRim * shell;
        float dye = 0.5 + 0.5 * sin(q.x * 1.9 + q.y * 1.3 - q.z * 0.8 + 0.6);
        float one = veil(before, f, -0.75, 7.5);
        float two = veil(before, f, 0.35, 9.0);
        float three = veil(before, f, 1.35, 7.5);
        vec3 light = mix(cool, mix(cool, warm, 0.35), dye) * one * 2.0;
        light += mix(warm, mix(warm, cool, 0.55), dye) * two * 3.1;
        light += mix(pale, warm, dye) * three * 2.3;
        float seen = exp(-haze * 0.55);
        veils += light * glow * stride * seen;
        haze += (one + two + three) * stride * 1.7;
        before = f;
    }
    float strong = max(veils.r, max(veils.g, veils.b));
    veils *= smoothstep(0.0, 0.62, strong) * 0.92 + 0.16;
    float even = dot(veils, vec3(0.3, 0.55, 0.15));
    veils = max(mix(vec3(even), veils, 1.28 + 0.22 * red), 0.0);
    veils *= 1.0 - 0.38 * red * smoothstep(0.35, 0.0, abs(strong - 0.55));
    body += veils;
    body += mix(warm, pale, 0.5) * exp(-r * r * 2.6) * (0.02 + 0.34 * uCore);
    body *= lit;
    body *= 1.0 - mix(0.46, 0.16, uPaper) * smoothstep(0.50, 1.0, r) * (1.0 - 0.70 * uRim);
    body += mix(first, second, 0.5 + 0.4 * p.y) * 0.14 * uPaper;
    body += vec3(0.115, 0.115, 0.125) * (1.0 - uLife) * (0.6 + 0.7 * z);

    vec2 dir = p / max(r, 0.001);
    float below = smoothstep(0.1, 1.0, dot(dir, normalize(vec2(0.42, 0.90))));
    float above = smoothstep(0.25, 1.0, dot(dir, normalize(vec2(-0.55, -0.83))));
    float crescent = smoothstep(0.62, 0.95, r) * (1.0 - smoothstep(0.95, 1.0, r));
    body += mix(second, pale, 0.45) * crescent * below * (0.42 + 0.55 * uRim) * lit;

    float hair = 1.0 + uSmall;
    float line = smoothstep(1.0 - 0.055 * hair, 1.0 - 0.020 * hair, r) * (1.0 - smoothstep(1.0 - 0.018 * hair, 1.0, r));
    body += vec3(1.0) * line * (0.10 + 0.52 * above + 0.20 * below) * mix(0.55, 1.0, uLife);
    float sheen = smoothstep(0.86, 0.60, r) * smoothstep(0.30, 0.86, r) * above * above;
    body += vec3(1.0) * sheen * 0.13;
    body += mix(first, second, 0.5 + 0.5 * dir.y) * edge * 0.34 * uRim * uLife;

    float peak = max(body.r, max(body.g, body.b));
    float held = 1.0 - exp(-(1.28 - 0.22 * red) * peak);
    vec3 color = body / max(peak, 0.001) * held;
    color = mix(color, vec3(held), mix(0.42, 0.14, red) * smoothstep(0.62, 1.0, held));
    fragColor = vec4(color * inside, inside) + around * (1.0 - inside);
}
