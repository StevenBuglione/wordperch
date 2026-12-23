#version 460 core
#include <flutter/runtime_effect.glsl>

uniform vec2 uSize;
uniform vec4 uTone;
uniform vec4 uBend;
uniform vec4 uShade;
uniform vec4 uRim;
uniform vec4 uTouch;
uniform vec4 uPlace;
uniform vec4 uBoxes[5];
uniform vec4 uCorners[5];
uniform sampler2D uBehind;

out vec4 fragColor;

const int taps = 32;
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

vec2 nearest(vec2 point) {
    float least = 1e5;
    vec2 found = vec2(31.0, 1.0);
    for (int i = 0; i < 5; i++) {
        if (float(i) >= uPlace.y) break;
        float next = box(point, uBoxes[i], uCorners[i]);
        if (next < least) {
            least = next;
            found = vec2(min(uBoxes[i].z, uBoxes[i].w), uCorners[i].y);
        }
    }
    return found;
}

vec3 tone(vec3 color) {
    float light = dot(color, luma);
    float far = max(mix(light, 1.0 - light, uTone.w), 1e-4);
    float kept = uTone.z * (1.0 - exp(-uTone.y * far / uTone.z));
    float body = mix(uTone.x + kept, 1.0 - uTone.x - kept, uTone.w);
    float strong = max(far, 0.75 * max(color.r, max(color.g, color.b)));
    float vivid = uBend.w * uTone.z * (1.0 - exp(-uTone.y * strong / uTone.z)) / (uTone.y * strong);
    vec3 hue = color - light;
    float most = max(hue.r, max(hue.g, hue.b));
    float least = min(hue.r, min(hue.g, hue.b));
    body -= uTone.w * 0.1 * (most - least);
    float fits = most > 1e-4 ? max(0.96 - body, 0.0) / most : vivid;
    vivid = mix(vivid, min(vivid, fits), uTone.w);
    return clamp(vec3(body) + vivid * hue, 0.0, 1.0);
}

vec2 bent(vec2 point, float outside, float half_side) {
    float band = min(uBend.y, half_side * 0.62);
    float inside = -outside;
    if (inside >= band) return point;
    float step_size = 1.0 / uPlace.x;
    vec2 slope = vec2(
        edge(point + vec2(step_size, 0.0)) - outside,
        edge(point + vec2(0.0, step_size)) - outside);
    vec2 outward = slope / max(length(slope), 1e-4);
    float near = 1.0 - max(inside, 0.0) / band;
    return point - outward * uBend.x * min(half_side / 24.0, 1.0) * pow(near, 2.2);
}

vec3 seen(vec2 origin) {
    vec4 total = vec4(0.0);
    float weight = 0.0;
    for (int i = 0; i < taps; i++) {
        float ring = sqrt((float(i) + 0.5) / float(taps));
        float turn = float(i) * golden;
        float share = exp(-2.0 * ring * ring);
        total += share * behind(origin + uBend.z * ring * vec2(cos(turn), sin(turn)));
        weight += share;
    }
    total /= weight;
    return total.rgb + (1.0 - total.a) * uTone.w;
}

vec4 glass(vec2 point, float outside) {
    float cover = clamp(0.5 - outside * uPlace.x, 0.0, 1.0);
    float shade = 0.0;
    if (cover < 1.0 && uShade.x > 0.0) {
        float below = edge(point - vec2(0.0, uShade.y));
        shade = uShade.x * (1.0 - smoothstep(-uShade.z, uShade.z * 1.6, below));
        shade += uShade.w * (1.0 - smoothstep(0.0, 0.9, outside));
    }
    vec2 shape = nearest(point);
    vec3 color = vec3(0.0);
    if (cover > 0.0) {
        float inside = max(-outside, 0.0);
        color = tone(seen(bent(point, outside, shape.x)));
        float glow = clamp((uRim.y - inside) / uRim.y, 0.0, 1.0);
        float lit = inside < uRim.y ? uRim.x * (0.35 + 0.65 * glow) : 0.0;
        color = clamp(color * (1.0 + lit) + uRim.z * glow, 0.0, 1.0);
        vec2 away = point - uTouch.xy;
        float touch = uTouch.w * exp(-dot(away, away) / (uTouch.z * uTouch.z));
        color += touch * (1.0 - color);
    }
    return vec4(color * cover, cover + shade * (1.0 - cover)) * shape.y * uPlace.w;
}

void main() {
    vec2 point = FlutterFragCoord().xy / uPlace.x;
    float outside = edge(point);
    bool far = outside > uShade.z * 1.6 + uShade.y + 1.0;
    fragColor = far ? vec4(0.0) : glass(point, outside);
}
