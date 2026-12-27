#version 460 core
#include <flutter/runtime_effect.glsl>

precision highp float;

uniform vec2 uSize;
uniform float uDrift;
uniform float uStrength;
uniform vec3 uFirst;
uniform vec3 uSecond;
uniform vec3 uCanvas;
uniform float uGrain;

out vec4 fragColor;

float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}

void main() {
    vec2 at = FlutterFragCoord().xy;
    vec2 u = at / uSize;
    vec2 p = vec2(u.x, u.y * 1.5);
    float t = uDrift * 0.16;
    vec2 w = vec2(noise(p * 1.5 + vec2(t, -t * 0.7)),
                  noise(p * 1.5 + vec2(9.0 - t * 0.8, 3.0 + t)));
    float d = p.x * 1.5 + p.y * 2.1 + w.x * 2.3;
    float e = p.x * 2.2 - p.y * 1.5 + w.y * 2.5;
    float a = 0.5 + 0.5 * sin(d * 2.3 - t * 1.5);
    float b = 0.5 + 0.5 * sin(e * 2.0 + t * 1.2 + 1.4);
    a *= a;
    b *= b;
    b *= 1.0 - a * 0.75;
    float la = pow(a, 9.0), lb = pow(b, 10.0);
    vec3 c = uFirst * a * 0.62 + uSecond * b * 0.6
           + mix(uFirst, vec3(1.0), 0.45) * la * 0.16
           + mix(uSecond, vec3(1.0), 0.35) * lb * 0.12;
    c += uFirst * 0.1 + uSecond * 0.12;
    c *= uStrength * 0.85 * mix(1.0, 0.12, smoothstep(0.0, 0.95, u.y));
    c = c / (1.0 + c * 0.5);
    float shown = 1.0 - smoothstep(0.35, 1.0, u.y);
    c = mix(uCanvas, max(c, uCanvas * 0.6), shown);
    c += (hash(at) - 0.5) * 0.012 * uGrain;
    fragColor = vec4(max(c, 0.0), 1.0);
}
