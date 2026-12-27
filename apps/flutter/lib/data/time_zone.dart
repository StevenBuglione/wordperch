import 'time_zone_native.dart'
    if (dart.library.js_interop) 'time_zone_web.dart'
    as platform;

typedef ZoneName = Future<String?> Function();

Future<String?> deviceZone() async {
  try {
    final name = await platform.zoneName();
    return name == null || name.isEmpty ? null : name;
  } on Object catch (_) {
    return null;
  }
}
