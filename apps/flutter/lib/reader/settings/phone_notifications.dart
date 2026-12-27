import 'package:material_ui/material_ui.dart';

import '../../data/reader_account.dart';
import '../../domain/settings_map.dart';
import '../account_controls.dart';
import '../alert_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../wide/settings_alerts.dart';
import 'pane.dart';
import 'phone_rows.dart';

class PhoneNotificationsPage extends StatelessWidget implements BroadSettings {
  const PhoneNotificationsPage(this.session, {super.key});
  final LibrarySession session;

  @override
  bool get broad => true;

  @override
  Widget build(BuildContext context) {
    final account = session.account;
    return AccountPanel<Values>.list(
      context.words.settingsSectionNotifications,
      account.preferences,
      (context, values, update, refresh) {
        final w = context.words;
        Future<void> save(String key, String next, {bool alerting = false}) =>
            update(() async {
              final changed = await account.change(key, next);
              if (alerting &&
                  session.alerts.device != null &&
                  !session.alerts.enabled &&
                  !await session.alerts.enable(true) &&
                  context.mounted) {
                toast(
                  context,
                  w.settingsAlertsBlocked(
                    displayOf(context).roomy
                        ? w.wideSettingsThisPhone
                        : w.settingsThisPhone,
                  ),
                );
              }
              await session.alerts.changed(changed);
              return changed;
            });
        final phone = switch (session.alerts.device) {
          final device? => device.form == 'phone',
          null => !displayOf(context).roomy,
        };
        Widget news(PhoneSetting setting, String key, String label) =>
            PhoneToggle(
              label,
              alerts(values[key], phone: phone),
              (on) => save(key, alertRoute(on: on), alerting: on),
              key: ValueKey(setting),
            );
        final reminder = values['notify.reminder'];
        final quiet = values['notify.quiet'];
        final settings = [
          PhoneGroup(
            [
              news(
                PhoneSetting.newBooks,
                'notify.newBooks',
                w.clientUpdateBooks,
              ),
              news(PhoneSetting.xrayGuides, 'notify.xray', w.clientUpdateXray),
              news(
                PhoneSetting.adminReplies,
                'notify.admin',
                w.clientAdminReplies,
              ),
              if (session.reader.helpers)
                news(
                  PhoneSetting.helperMessages,
                  'notify.helpers',
                  w.helpersAlerts,
                ),
              PhoneToggle(
                w.phoneReminder,
                reminds(reminder),
                (on) => save(
                  'notify.reminder',
                  reminderTime(on: on),
                  alerting: on && session.alerts.remindsHere,
                ),
                subtitle: _reminded(
                  context,
                  reminder,
                  here: session.alerts.remindsHere,
                ),
                key: const ValueKey(PhoneSetting.readingReminder),
              ),
            ],
            footer: displayOf(context).roomy
                ? w.widePhoneNewsNote
                : w.phoneNewsNote,
          ),
          AlertControls(
            session.alerts,
            key: const ValueKey(PhoneSetting.deviceAlerts),
          ),
          if (keptQuietHours(quiet))
            PhoneGroup(
              [
                PhoneToggle(
                  w.settingsQuietHours,
                  true,
                  (_) => save('notify.quiet', 'off'),
                  subtitle: switch (quiet) {
                    '21-7' => w.appAlertsQuiet_21_7,
                    '23-8' => w.appAlertsQuiet_23_8,
                    _ => quiet,
                  },
                  key: const ValueKey(PhoneSetting.quietHours),
                ),
              ],
              footer: displayOf(context).roomy
                  ? w.widePhoneQuietNote
                  : w.phoneQuietNote,
            ),
        ];
        bool on(String key) => alerts(values[key], phone: phone);
        return AccountList(
          refresh,
          padding: accountInsets(context),
          children: SettingsPane.holds(context)
              ? [
                  PaneColumns([
                    NewsPreview((
                      books: on('notify.newBooks'),
                      guides: on('notify.xray'),
                      replies: on('notify.admin'),
                      reminder: reminds(reminder),
                    )),
                  ], settings),
                ]
              : settings,
        );
      },
    );
  }
}

String? _reminded(BuildContext context, String? time, {required bool here}) {
  final w = context.words;
  final at = switch (time) {
    '19:00' => w.appAlertsReminder_19,
    '20:00' => w.appAlertsReminder_20,
    '21:00' => w.appAlertsReminder_21,
    '22:00' => w.appAlertsReminder_22,
    _ => null,
  };
  return here ? at : [?at, w.phoneReminderElsewhere].join('\n');
}
