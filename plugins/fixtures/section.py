"""Appends a plugin's manifest to a component as its top-level `wordperch-plugin` custom section (#269).

Usage: python3 -I section.py <component> <plugin.json> <out>. The manifest is written as compact JSON, at most 64 KiB.
"""

import json
import sys


def leb128(value: int) -> bytes:
    out = bytearray()
    while True:
        byte = value & 0x7F
        value >>= 7
        if value:
            out.append(byte | 0x80)
        else:
            out.append(byte)
            return bytes(out)


def main() -> None:
    component, manifest, out = sys.argv[1:4]
    data = open(component, "rb").read()
    # A component's preamble: \0asm, version 0x0d, layer 1.
    if data[:8] != b"\x00asm\x0d\x00\x01\x00":
        sys.exit(f"{component} is not a component")
    with open(manifest, encoding="utf-8") as file:
        body = json.dumps(json.load(file), separators=(",", ":"), ensure_ascii=False).encode()
    if len(body) > 64 * 1024:
        sys.exit(f"{manifest} is over 64 KiB")
    name = b"wordperch-plugin"
    payload = leb128(len(name)) + name + body
    with open(out, "wb") as file:
        file.write(data + b"\x00" + leb128(len(payload)) + payload)


if __name__ == "__main__":
    main()
