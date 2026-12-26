enum Barrier { offline, tailscaleOff, tailscaleMissing, tailscaleNoStore }

typedef Standing = ({
  bool connected,
  bool online,
  bool tailscale,
  bool store,
  List<List<int>> tunnels,
});

const _own = [0xfd, 0x7a, 0x11, 0x5c, 0xa1, 0xe0];

bool insideTailscale(List<int> address) => switch (address.length) {
  4 => address[0] == 100 && address[1] & 0xc0 == 64,
  16 => Iterable<int>.generate(6).every((at) => address[at] == _own[at]),
  _ => false,
};

bool ownDevice(String host) =>
    const {'localhost', '127.0.0.1', '::1'}.contains(host);

bool _tailscaleName(String host) => host.toLowerCase().endsWith('.ts.net');

Barrier? barrierTo(String host, List<List<int>> found, Standing now) {
  if (ownDevice(host)) return null;
  if (!now.connected) return Barrier.offline;
  if (now.tunnels.any(insideTailscale)) return null;
  final needs =
      found.any(insideTailscale) ||
      found.isEmpty && now.online && _tailscaleName(host);
  if (!needs) return null;
  if (now.tailscale) return Barrier.tailscaleOff;
  return now.store ? Barrier.tailscaleMissing : Barrier.tailscaleNoStore;
}
