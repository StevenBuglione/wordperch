"""console.py PORT COMMAND... : one command on an emulator's own loopback console."""
import socket, sys
from pathlib import Path
def ask(port, command, timeout=120):
    with socket.create_connection(("127.0.0.1", port), 5) as s:
        s.settimeout(timeout); f = s.makefile("rwb")
        def answer():
            out = []
            while line := f.readline():
                line = line.decode().strip()
                if line == "OK" or line.startswith("KO"): return out, line
                out.append(line)
            return out, "closed"
        hello, _ = answer()
        found = next((l.strip("'") for l in hello if l.startswith("'")), None)
        if found:
            f.write(f"auth {Path(found).read_text().strip()}\n".encode()); f.flush(); answer()
        f.write((command + "\n").encode()); f.flush()
        return answer()
if __name__ == "__main__":
    out, end = ask(int(sys.argv[1]), " ".join(sys.argv[2:])); print("\n".join([*out, end]))
