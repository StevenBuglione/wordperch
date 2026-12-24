#version 460 core
#include <flutter/runtime_effect.glsl>

uniform vec2 uSize;
uniform vec4 uPlace;
uniform vec4 uBend;
uniform vec4 uShade;
uniform vec4 uTouch;
uniform vec4 uBoxes[5];
uniform vec4 uCorners[5];
uniform vec4 uTones[5];
uniform vec4 uLines[5];
uniform sampler2D uBehind;

out vec4 fragColor;

const float golden = 2.39996323;
const vec3 luma = vec3(0.2126, 0.7152, 0.0722);

vec4 behind(vec2 point) {
    vec2 uv = clamp(point * uPlace.x / uSize, vec2(0.0), vec2(1.0));
#ifdef IMPELLER_TARGET_OPENGLES
    uv.y = 1.0 - uv.y;
#endif
    return texture(uBehind, uv);
}

float box(vec2 point, vec4 place, vec4 corner) {
    vec2 q = abs(point - place.xy) - place.zw + corner.z;
    vec2 far = max(q, 0.0);
    float along = corner.w > 2.001 && min(far.x, far.y) > 0.0
        ? pow(pow(far.x, corner.w) + pow(far.y, corner.w), 1.0 / corner.w)
        : length(far);
    return along + min(max(q.x, q.y), 0.0) - corner.z;
}

float edge(vec2 point) {
    float nearest = 1e5;
    float melt = uPlace.z;
    for (int i = 0; i < 5; i++) {
        if (float(i) >= uPlace.y) break;
        float next = box(point, uBoxes[i], uCorners[i]);
        float close = max(melt - abs(nearest - next), 0.0) / max(melt, 0.001);
        nearest = min(nearest, next) - close * close * melt * 0.25;
    }
    return nearest;
}

void piece(vec2 point, out vec2 shape, out vec4 tone, out vec4 line) {
    float least = 1e5;
    for (int i = 0; i < 5; i++) {
        if (float(i) >= uPlace.y) break;
        least = min(least, box(point, uBoxes[i], uCorners[i]));
    }
    float reach = max(uPlace.z, 0.01);
    float total = 0.0;
    shape = vec2(0.0);
    tone = vec4(0.0);
    line = vec4(0.0);
    for (int i = 0; i < 5; i++) {
        if (float(i) >= uPlace.y) break;
        float apart = box(point, uBoxes[i], uCorners[i]) - least;
        float share = max(1.0 - apart / reach, 0.0);
        share *= share;
        total += share;
        shape += share * vec2(min(uBoxes[i].z, uBoxes[i].w), uCorners[i].y);
        tone += share * uTones[i];
        line += share * uLines[i];
    }
    total = max(total, 1e-4);
    shape /= total;
    tone /= total;
    line /= total;
}

vec2 bent(vec2 point, float outside, float half_side) {
    float scale = min(half_side, uBend.z);
    float band = uBend.y * scale;
    float inside = -outside;
    if (inside >= band) return point;
    float step_size = 1.0 / uPlace.x;
    vec2 slope = vec2(
        edge(point + vec2(step_size, 0.0)) - outside,
        edge(point + vec2(0.0, step_size)) - outside);
    vec2 outward = slope / max(length(slope), 1e-4);
    float near = 1.0 - max(inside, 0.0) / band;
    return point - outward * uBend.x * scale * pow(near, uBend.w);
}

vec3 seen(vec2 origin, float blur, float taps) {
    vec4 total = vec4(0.0);
    float weight = 0.0;
    for (int i = 0; i < 64; i++) {
        if (float(i) >= taps) break;
        float ring = sqrt((float(i) + 0.5) / taps);
        float turn = float(i) * golden;
        float share = exp(-2.0 * ring * ring);
        total += share * behind(origin + blur * 2.4 * ring * vec2(cos(turn), sin(turn)));
        weight += share;
    }
    total /= weight;
    return total.rgb;
}

vec4 glass(vec2 point, float outside) {
    float cover = clamp(0.5 - outside * uPlace.x, 0.0, 1.0);
    vec2 shape;
    vec4 tone;
    vec4 line;
    piece(point, shape, tone, line);
    float shade = 0.0;
    if (cover < 1.0 && line.z > 0.0) {
        float below = edge(point - vec2(0.0, uShade.x));
        shade = line.z * (1.0 - smoothstep(-uShade.y, uShade.z, below));
    }
    vec3 color = vec3(0.0);
    if (cover > 0.0) {
        float inside = max(-outside, 0.0);
        color = seen(bent(point, outside, shape.x), tone.w, line.w);
        float light = dot(color, luma);
        color = vec3(tone.x + tone.y * light) + tone.z * (color - light);
        float glow = inside < uShade.w
            ? max(1.13 - 0.83 * inside / uShade.w, 0.0) : 0.0;
        color = clamp(color + glow * (line.x + line.y * color), 0.0, 1.0);
        vec2 away = point - uTouch.xy;
        float touch = uTouch.w * exp(-dot(away, away) / (uTouch.z * uTouch.z));
        color += touch * (1.0 - color);
    }
    return vec4(color * cover, cover + shade * (1.0 - cover)) * shape.y * uPlace.w;
}

void main() {
    vec2 point = FlutterFragCoord().xy / uPlace.x;
    float outside = edge(point);
    bool far = outside > uShade.z + uShade.x + 1.0;
    fragColor = far ? vec4(0.0) : glass(point, outside);
}
