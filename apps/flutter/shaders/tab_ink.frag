#version 460 core
#include <flutter/runtime_effect.glsl>

uniform vec2 uInk;
uniform vec2 uTexel;
uniform vec2 uLens;
uniform float uOffset;
uniform float uStrength;
uniform sampler2D uImage;

out vec4 fragColor;

vec4 ink(vec2 point) {
    vec2 uv = point * uTexel;
    float outside = max(abs(uv.x - 0.5), abs(uv.y - 0.5));
    return texture(uImage, uv) * (1.0 - step(0.5, outside));
}

void main() {
    vec2 point = FlutterFragCoord().xy;
    vec2 delta = point - 0.5 * uInk - vec2(uOffset, 0.0);
    float radius = min(uLens.x, uLens.y);
    float flatWidth = uLens.x - radius;
    delta.x -= clamp(delta.x, -flatWidth, flatWidth);
    float distanceToAxis = length(delta);
    vec2 normal = delta / max(distanceToAxis, 1.0);
    float edge = clamp((distanceToAxis / radius - 0.56) / 0.44, 0.0, 1.0);
    float bend = edge * edge * uStrength;
    vec2 center = point - normal * (5.6 * bend);
    vec2 spread = normal * (1.55 * bend);
    vec4 mid = ink(center);
    vec4 inner = ink(center - spread);
    vec4 outer = ink(center + spread);
    vec4 nearInner = ink(center - 0.5 * spread);
    vec4 nearOuter = ink(center + 0.5 * spread);
    vec4 avg = (inner + outer + 2.0 * (mid + nearInner + nearOuter)) * 0.125;
    vec3 rgb = mix(avg.rgb, vec3(mid.r, inner.g, outer.b), 0.36);
    rgb.r += 0.17 * abs(inner.g - outer.g) * (avg.b - avg.r);
    fragColor = vec4(rgb, max(avg.a, max(max(rgb.r, rgb.g), rgb.b)));
}
