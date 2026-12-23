import '../data/api/models.g.dart' show SignedInDevice, SignedInDeviceKind;

class DeviceGroups {
  DeviceGroups(List<SignedInDevice> devices)
    : here = devices.where((d) => d.current).firstOrNull,
      handhelds = _others(devices, const {
        SignedInDeviceKind.phone,
        SignedInDeviceKind.tablet,
      }),
      tvs = _others(devices, const {SignedInDeviceKind.tv}),
      browsers = _others(devices, const {SignedInDeviceKind.browser}),
      unknown = _others(devices, const {SignedInDeviceKind.unknown});

  final SignedInDevice? here;
  final List<SignedInDevice> handhelds, tvs, browsers, unknown;
  bool get alone =>
      handhelds.isEmpty && tvs.isEmpty && browsers.isEmpty && unknown.isEmpty;

  static List<SignedInDevice> _others(
    List<SignedInDevice> all,
    Set<SignedInDeviceKind> kinds,
  ) => [
    for (final device in all)
      if (!device.current && kinds.contains(device.kind)) device,
  ];
}

enum LastSeen { never, now, minutes, hours, yesterday, days, date }

({LastSeen unit, int count}) lastSeen(int? at, DateTime now) {
  if (at == null) return (unit: LastSeen.never, count: 0);
  final then = DateTime.fromMillisecondsSinceEpoch(at * 1000);
  final ago = now.difference(then);
  if (ago.inMinutes < 6) return (unit: LastSeen.now, count: 0);
  if (ago.inMinutes < 60) {
    return (unit: LastSeen.minutes, count: ago.inMinutes);
  }
  final days = DateTime.utc(
    now.year,
    now.month,
    now.day,
  ).difference(DateTime.utc(then.year, then.month, then.day)).inDays;
  if (days == 0) return (unit: LastSeen.hours, count: ago.inHours);
  if (days == 1) return (unit: LastSeen.yesterday, count: 1);
  if (days < 7) return (unit: LastSeen.days, count: days);
  return (unit: LastSeen.date, count: days);
}
