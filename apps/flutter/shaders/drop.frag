#version 460 core
#include <flutter/runtime_effect.glsl>

uniform vec4 uPicture;
uniform vec4 uLook;
uniform vec4 uBody;
uniform vec4 uTip;
uniform vec4 uRound;
uniform vec4 uBend;
uniform sampler2D uInk;

out vec4 fragColor;

float box(vec2 point, vec4 place, vec2 corner) {
    vec2 q = abs(point - place.xy) - place.zw + corner.x;
    vec2 far = max(q, 0.0);
    float along = corner.y > 2.001 && min(far.x, far.y) > 0.0
        ? pow(pow(far.x, corner.y) + pow(far.y, corner.y), 1.0 / corner.y)
        : length(far);
    return along + min(max(q.x, q.y), 0.0) - corner.x;
}

float edge(vec2 point) {
    float body = box(point, uBody, uRound.xy);
    if (uTip.z <= 0.0) return body;
    float tip = box(point, uTip, uRound.zw);
    float close = max(uLook.x - abs(body - tip), 0.0) / max(uLook.x, 0.001);
    return min(body, tip) - close * close * uLook.x * 0.25;
}

void main() {
    vec2 point = FlutterFragCoord().xy;
    float outside = edge(point);
    float cover = clamp(0.5 - outside * uLook.y, 0.0, 1.0);
    vec2 from = point;
    float inside = max(-outside, 0.0);
    float reach = min(min(uBody.z, uBody.w), uBend.z);
    float band = max(uBend.y * reach, 0.01);
    if (inside < band) {
        vec2 slope = vec2(
            edge(point + vec2(0.5, 0.0)) - outside,
            edge(point + vec2(0.0, 0.5)) - outside);
        float near = 1.0 - inside / band;
        from -= slope / max(length(slope), 1e-4) * uBend.x * reach
            * (1.0 - sqrt(max(1.0 - near * near, 0.0)));
    }
    vec2 uv = (from - uPicture.xy) / uPicture.zw;
    bool out_of_it = min(uv.x, uv.y) < 0.0 || max(uv.x, uv.y) > 1.0;
    fragColor = out_of_it ? vec4(0.0) : texture(uInk, uv) * cover * uLook.z;
}
