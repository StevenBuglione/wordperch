#version 460 core
#include <flutter/runtime_effect.glsl>

uniform vec2 uSize;
uniform float uAxis;
uniform float uTilt;
uniform float uRadius;
uniform float uMirror;
uniform float uPixel;
uniform float uShade;
uniform vec3 uBack;
uniform sampler2D uPage;

out vec4 fragColor;

const float kPi = 3.14159265;

float inside(vec2 p) {
    vec2 near = min(p, uSize - p) / uPixel + 0.5;
    return clamp(near.x, 0.0, 1.0) * clamp(near.y, 0.0, 1.0);
}

float beyond(vec2 p) {
    vec2 out2 = max(max(-p, p - uSize), 0.0);
    return length(out2);
}

vec4 printed(vec2 p) {
    vec2 q = clamp(p / uSize, 0.0, 1.0);
    if (uMirror > 0.5) q.x = 1.0 - q.x;
    return texture(uPage, q);
}

vec4 over(vec4 top, vec4 under) {
    return top + under * (1.0 - top.a);
}

void main() {
    vec2 at = FlutterFragCoord().xy;
    if (uMirror > 0.5) at.x = uSize.x - at.x;
    vec2 along = normalize(vec2(1.0, uTilt));
    float high = max(uSize.x * along.x, uSize.x * along.x + uSize.y * along.y);
    float axis = uAxis;
    float lifted = high - axis;
    float d = dot(at, along) - axis;
    float r = uRadius;
    float strength = uShade * smoothstep(0.0, r * 1.2, lifted);
    vec4 color = vec4(0.0);

    float thrown = d > 0.0 ? exp(-max(d - r * 0.6, 0.0) / (r * 0.7)) : 1.0;
    float ground = step(0.0, at.y) * strength * 0.42 * thrown;
    color = vec4(0.0, 0.0, 0.0, ground);

    if (d <= 0.0) {
        color = over(printed(at) * inside(at), color);
    } else if (d < r) {
        float bend = asin(d / r);
        vec2 p = at + along * (r * bend - d);
        float dark = 1.0 - strength * 0.55 * pow(d / r, 2.2);
        vec4 face = printed(p);
        face.rgb *= dark;
        color = over(face * inside(p), color);
    }

    if (d < r) {
        float bend = d <= 0.0 ? kPi : kPi - asin(d / r);
        float reach = d <= 0.0 ? kPi * r - d : r * bend;
        vec2 p = at + along * (reach - d);
        float cover = inside(p);
        float gap = beyond(p);
        float dim = (1.0 - cover) * strength * 0.34 * exp(-gap / (r * 0.42))
            * step(0.0, uSize.x - at.x);
        color = over(vec4(0.0, 0.0, 0.0, dim), color);
        if (cover > 0.0) {
            vec3 ink = printed(p).rgb;
            float turned = -cos(bend);
            float light = mix(1.0 - 0.34 * uShade - 0.1, 1.0, smoothstep(0.0, 1.0, turned));
            float sheen = 0.05 * exp(-pow((turned - 0.72) * 5.0, 2.0));
            vec3 back = mix(uBack, ink, 0.07) * light + sheen;
            color = over(vec4(clamp(back, 0.0, 1.0), 1.0) * cover, color);
        }
    }
    fragColor = color;
}
