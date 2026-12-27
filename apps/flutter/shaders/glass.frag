#version 460 core
#include <flutter/runtime_effect.glsl>

uniform vec2 uSize;
uniform vec4 uPlace;
uniform vec4 uStage;
uniform vec4 uBend;
uniform vec4 uShade;
uniform vec4 uTouch;
uniform vec4 uEdge;
uniform vec4 uLine;
uniform vec4 uMarkBox;
uniform vec4 uMarkCorner;
uniform vec4 uMark;
uniform vec4 uBoxes[5];
uniform vec4 uCorners[5];
uniform vec4 uWash[2];
uniform vec4 uTint[2];
uniform vec4 uCover[2];
uniform vec4 uDetail[2];
uniform sampler2D uBehind;

out vec4 fragColor;

const vec3 luma = vec3(0.2126, 0.7152, 0.0722);

vec4 behind(vec2 point) {
    vec2 uv = clamp(point * uPlace.x / uSize, vec2(0.0), vec2(1.0));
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

vec3 piece(vec2 point) {
    float least = 1e5;
    for (int i = 0; i < 5; i++) {
        if (float(i) >= uPlace.y) break;
        least = min(least, box(point, uBoxes[i], uCorners[i]));
    }
    float reach = max(uPlace.z, 0.01);
    float total = 0.0;
    vec3 shape = vec3(0.0);
    for (int i = 0; i < 5; i++) {
        if (float(i) >= uPlace.y) break;
        float apart = box(point, uBoxes[i], uCorners[i]) - least;
        float share = max(1.0 - apart / reach, 0.0);
        share *= share;
        total += share;
        shape += share * vec3(min(uBoxes[i].z, uBoxes[i].w), uCorners[i].y, uCorners[i].x);
    }
    return shape / max(total, 1e-4);
}

vec2 outward(vec2 point, float outside) {
    float step_size = 1.0 / uPlace.x;
    vec2 slope = vec2(
        edge(point + vec2(step_size, 0.0)) - outside,
        edge(point + vec2(0.0, step_size)) - outside);
    return slope / max(length(slope), 1e-4);
}

vec2 bent(vec2 point, float outside, float half_side, vec2 away) {
    float scale = min(half_side, uBend.z);
    float band = uBend.y * scale;
    float inside = max(-outside, 0.0);
    if (inside >= band) return point;
    float near = 1.0 - inside / band;
    return point - away * uBend.x * scale * (1.0 - sqrt(max(1.0 - near * near, 0.0)));
}

vec3 softly(vec2 point, float spread) {
    vec3 total = vec3(0.0);
    float weight = 0.0;
    for (int i = 0; i < 16; i++) {
        float ring = sqrt((float(i) + 0.5) / 16.0);
        float turn = float(i) * 2.39996323;
        float share = exp(-2.0 * ring * ring);
        total += share * behind(point + spread * 2.4 * ring * vec2(cos(turn), sin(turn))).rgb;
        weight += share;
    }
    return total / weight;
}

float curve(vec4 of, float light) {
    return of.x + light * (of.y + light * (of.z + light * of.w));
}

vec4 detailed(vec3 under, float size) {
    float light = dot(under, luma);
    vec4 tint = mix(uTint[0], uTint[1], size);
    vec3 color = vec3(curve(mix(uDetail[0], uDetail[1], size), light))
        + (tint.z + tint.w * light) * (under - light);
    float solid = curve(mix(uCover[0], uCover[1], size), light);
    return clamp(vec4(color, solid), 0.0, 1.0);
}

vec4 settled(vec2 from, float size) {
    vec2 near = uEdge.z * (1.0 - size) * vec2(1.0, 0.5);
    if (near.x <= 0.0) return detailed(behind(from).rgb, size);
    vec2 turned = vec2(-near.y, near.x);
    return 0.25 * (detailed(behind(from + near).rgb, size)
        + detailed(behind(from - near).rgb, size)
        + detailed(behind(from + turned).rgb, size)
        + detailed(behind(from - turned).rgb, size));
}

vec4 glass(vec2 point, float outside) {
    vec3 shape = piece(point);
    float sizes = uBend.w - uStage.w;
    float part = sizes == 0.0 ? 1.0 : clamp((shape.z - uStage.w) / sizes, 0.0, 1.0);
    if (part <= 0.0) return vec4(0.0);
    float cover = clamp(0.5 - outside * uPlace.x, 0.0, 1.0);
    float calm = max(uBend.y * min(shape.x, uBend.z), 12.0);
    vec2 away = -outside < calm ? outward(point, outside) : vec2(0.0);
    float shade = 0.0;
    if (cover < 1.0 && uStage.y > 0.0) {
        float below = edge(point - vec2(0.0, uShade.x));
        shade = mix(uShade.w, uStage.z, shape.z) * (1.0 - smoothstep(-uShade.y, uShade.z, below));
        float line = mix(uLine.y, uLine.x, away.x * away.x)
            * max(1.0 - max(outside, 0.0) / uLine.w, 0.0);
        if (line > 0.0) {
            float light = dot(behind(point).rgb, luma);
            line *= 1.0 - uLine.z * max(2.0 * light - 1.0, 0.0);
            shade = 1.0 - (1.0 - shade) * (1.0 - line);
        }
    }
    vec3 color = vec3(0.0);
    float solid = 0.0;
    if (cover > 0.0) {
        float inside = max(-outside, 0.0);
        vec2 from = uStage.x > 0.0 ? point : bent(point, outside, shape.x, away);
        float chosen = uMark.w <= 0.0 ? 0.0 : uMark.w * clamp(
            0.5 - box(point, uMarkBox, uMarkCorner) * uPlace.x, 0.0, 1.0);
        float upright = away.y * away.y;
        float glow = (0.4 * upright + 0.6 * pow(upright, 5.0))
            * (0.9 * exp(-inside * inside) + 0.16 * exp(-inside * 0.38));
        if (uStage.x > 0.0) {
            vec3 under = behind(from).rgb;
            float light = dot(under, luma);
            vec4 tint = mix(uTint[0], uTint[1], shape.z);
            vec4 wash = mix(uWash[0], uWash[1], shape.z);
            color = vec3(curve(wash, light))
                + (tint.x + tint.y * light) * (under - light);
            solid = 1.0;
        } else {
            vec4 seen = chosen > 0.0
                ? detailed(softly(from, uMarkCorner.x * chosen), shape.z)
                : settled(from, shape.z);
            color = seen.rgb;
            solid = seen.a;
        }
        color = clamp(color, 0.0, 1.0);
        if (chosen > 0.0) {
            float bright = dot(color, luma);
            vec3 marked = vec3(uMark.x * bright + uMark.y * solid)
                + uMark.z * (color - bright);
            color = mix(color, clamp(marked, 0.0, 1.0), chosen);
        }
        color = clamp(color * (1.0 + glow * uEdge.y) + solid * glow * uEdge.x, 0.0, 1.0);
        if (uStage.x < 0.5) {
            vec2 apart = point - uTouch.xy;
            float touch = uTouch.w * exp(-dot(apart, apart) / (uTouch.z * uTouch.z));
            color = mix(color, vec3(1.0), touch);
            solid = mix(solid, 1.0, touch);
        }
    }
    return vec4(color * cover, solid * cover + shade * (1.0 - cover)) * shape.y * uPlace.w * part;
}

void main() {
    vec2 point = FlutterFragCoord().xy / uPlace.x;
    float outside = edge(point);
    bool far = outside > uShade.z + uShade.x + 1.0;
    fragColor = far ? vec4(0.0) : glass(point, outside);
}
