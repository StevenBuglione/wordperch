import '../../data/activity.dart';
import '../../data/api.dart';
import '../../data/pairing.dart';
import '../../data/reading_settings.dart';
import '../i18n/language.dart';
import '../library_session.dart';

/// Optional facts for the menu. One unsupported route must not prevent the
/// other rows or the device-local settings from opening.
class SettingsSummary {
  final ReadingActivity? activity;
  final int? devices;
  final Json? data;
  const SettingsSummary({this.activity, this.devices, this.data});

  static Future<SettingsSummary> load(
    LibrarySession session,
    ReadingSettings? settings,
  ) async {
    if (session.offline) return const SettingsSummary();
    Future<T?> attempt<T>(Future<T> Function() fetch) async {
      try {
        return await fetch();
      } catch (_) {
        return null;
      }
    }

    final api = session.api;
    final (activity, devices, data, showcase) = await (
      attempt(Activity(api).read),
      api.isDisplay
          ? Future<int?>.value()
          : attempt(() async => (await Pairing(api).devices()).length),
      attempt(session.account.data),
      attempt(() => api.get(Operation.showcase)),
    ).wait;
    final name = showcase?['name'];
    if (name is String &&
        name.trim().isNotEmpty &&
        name != settings?.serverName) {
      settings?.rememberServerName(name);
    }
    return SettingsSummary(activity: activity, devices: devices, data: data);
  }

  String reading(ReaderStrings w) {
    final stats = activity;
    if (stats == null) return '';
    if (stats.streak > 1) return w.settingsStreakSummary(stats.streak);
    final m = stats.periods['week']?['minutes'] ?? 0;
    if (m is! int) return '';
    final duration = m < 60
        ? w.optionsTimeMinutes(m)
        : m >= 600 || m % 60 == 0
        ? w.optionsTimeHours(m ~/ 60)
        : w.optionsTimeHoursMinutes(m ~/ 60, m % 60);
    return w.settingsThisWeekSummary(duration);
  }

  int count(String key) => data?[key] is int ? data![key] as int : 0;
  String get notes =>
      data == null ? '' : '${count("notes") + count("highlights")}';
}
