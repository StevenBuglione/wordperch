import '../../data/api.dart';
import '../../data/pairing.dart';
import '../../data/reading_settings.dart';
import '../library_session.dart';

class SettingsSummary {
  final int? devices;

  const SettingsSummary({this.devices});

  static Future<SettingsSummary> load(
    LibrarySession session,
    ReadingSettings? settings,
  ) async {
    if (session.offline) return const SettingsSummary();
    Future<T?> attempt<T>(Future<T> Function() fetch) async {
      try {
        return await fetch();
      } on Object catch (_) {
        return null;
      }
    }

    final api = session.api;
    final (devices, showcase) = await (
      api.isDisplay
          ? Future<int?>.value()
          : attempt(() async => (await Pairing(api).devices()).length),
      attempt(() => api.get(Operation.showcase)),
    ).wait;
    final name = showcase?['name'];
    if (name is String &&
        name.trim().isNotEmpty &&
        name != settings?.serverName) {
      settings?.rememberServerName(name);
    }
    return SettingsSummary(devices: devices);
  }
}
