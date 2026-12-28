import '../data/api/models.g.dart' show SignedInDevice, SignedInDeviceKind;

class DeviceGroups {
  DeviceGroups(List<SignedInDevice> devices, DateTime now)
    : this._(devices, {
        for (final device in devices)
          if (_quiet(device, now)) device.id,
      });

  DeviceGroups._(List<SignedInDevice> devices, Set<String> quiet)
    : here = devices.where((d) => d.current).firstOrNull,
      handhelds = _others(devices, quiet, const {
        SignedInDeviceKind.phone,
        SignedInDeviceKind.tablet,
      }),
      tvs = _others(devices, quiet, const {SignedInDeviceKind.tv}),
      browsers = _others(devices, quiet, const {SignedInDeviceKind.browser}),
      unknown = _others(devices, quiet, const {SignedInDeviceKind.unknown}),
      unused = [
        for (final device in devices)
          if (quiet.contains(device.id)) device,
      ];

  static const lately = Duration(days: 90);

  final SignedInDevice? here;
  final List<SignedInDevice> handhelds, tvs, browsers, unknown, unused;
  bool get alone =>
      handhelds.isEmpty &&
      tvs.isEmpty &&
      browsers.isEmpty &&
      unknown.isEmpty &&
      unused.isEmpty;

  static bool _quiet(SignedInDevice device, DateTime now) {
    if (device.current || device.reading != null) return false;
    final seen = device.lastActiveAt ?? device.signedInAt;
    return seen == null ||
        now.difference(DateTime.fromMillisecondsSinceEpoch(seen * 1000)) >
            lately;
  }

  static List<SignedInDevice> _others(
    List<SignedInDevice> all,
    Set<String> quiet,
    Set<SignedInDeviceKind> kinds,
  ) => [
    for (final device in all)
      if (!device.current &&
          !quiet.contains(device.id) &&
          kinds.contains(device.kind))
        device,
  ];
}

final _emulator = RegExp(r'^(sdk|aosp|generic|emulator)[ _]|_x86|goldfish');

bool isEmulatorName(String name) => _emulator.hasMatch(name.toLowerCase());

final _named = RegExp(
  r'^(.+) on (iPhone|iPad|Android|Chromebook|ChromeOS|Windows|Mac|macOS|Linux)$',
);

(String, String)? browserAndSystem(String name) =>
    switch (_named.firstMatch(name)) {
      final found? => (found[1]!, found[2]!),
      null => null,
    };

final _browser = RegExp(
  r'(?:^| on )(?:iphone|ipad|android|chromebook|windows|mac|linux)$',
);
final _tablet = RegExp(r'ipad|tablet|\btab\b');
final _tv = RegExp(r'\btv\b|television|televisor|bravia');
final _phone = RegExp(r'phone|pixel|galaxy|teléfono|móvil');

SignedInDeviceKind kindSaidBy(String? name) {
  final said = name?.toLowerCase().trim() ?? '';
  return switch (said) {
    'iphone' => SignedInDeviceKind.phone,
    'ipad' => SignedInDeviceKind.tablet,
    _ when _browser.hasMatch(said) => SignedInDeviceKind.browser,
    _ when _tablet.hasMatch(said) => SignedInDeviceKind.tablet,
    _ when _tv.hasMatch(said) => SignedInDeviceKind.tv,
    _ when _phone.hasMatch(said) => SignedInDeviceKind.phone,
    _ => SignedInDeviceKind.unknown,
  };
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
