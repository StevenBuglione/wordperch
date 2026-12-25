import 'package:flutter/foundation.dart';

import 'alerts/host.dart'
    if (dart.library.js_interop) 'alerts/web.dart'
    as platform;

Map<String, String> deviceHeaders(String kind, [String? name]) => {
  'X-WordPerch-Device-Kind': kind,
  if (name != null && name.trim().isNotEmpty)
    'X-WordPerch-Device-Name': Uri.encodeComponent(name.trim()),
};

Future<Map<String, String>> thisDevice({required bool tv}) async {
  if (kIsWeb) return deviceHeaders('browser');
  if (tv) return deviceHeaders('tv');
  try {
    if (await platform.device() case final device?) {
      return deviceHeaders(device.form, device.name);
    }
  } on Object catch (_) {}
  return deviceHeaders('phone');
}

Future<String?> thisDeviceName() async {
  try {
    final name = (await platform.givenName())?.trim() ?? '';
    return name.isEmpty ? null : name;
  } on Object catch (_) {
    return null;
  }
}
