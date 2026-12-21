import 'package:material_ui/material_ui.dart';

import '../../data/reader_account.dart';
import '../account_controls.dart';
import '../alert_controls.dart';
import '../i18n/language.dart';
import '../inbox.dart';
import '../library_session.dart';
import '../shelves.dart';
import 'heading.dart';
import 'phone_choice.dart';
import 'phone_rows.dart';

class PhoneNotifications extends StatelessWidget {
  const PhoneNotifications(
    this.session,
    this.values,
    this.save,
    this.refresh, {
    this.open,
    super.key,
  });
  final LibrarySession session;
  final Values values;
  final Future<void> Function(String, String) save;
  final BookAction? open;
  final RefreshCallback? refresh;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final delivery = {
      'inbox': w.appAlertsRouteInbox,
      'phone': w.appAlertsRoutePhone,
      'every': w.appAlertsRouteEvery,
      'off': w.appAlertsOff,
    };
    Widget choice(String key, String label, Values choices, String help) =>
        PhoneChoice<String>(
          label,
          choices,
          values[key],
          (value) => save(key, value),
          help: help,
        );
    final hold = values['notify.whileReading'];
    return AccountList(
      refresh,
      padding: accountInsets(context),
      children: [
        PhoneGroup([
          choice(
            'notify.newBooks',
            w.clientUpdateBooks,
            delivery,
            w.clientDeliveryNote,
          ),
          choice(
            'notify.xray',
            w.clientUpdateXray,
            delivery,
            w.clientDeliveryNote,
          ),
          choice(
            'notify.admin',
            w.clientAdminReplies,
            delivery,
            w.clientDeliveryNote,
          ),
        ], title: w.adminUpdates),
        PhoneGroup([
          choice('notify.quiet', w.settingsQuietHours, {
            'off': w.appAlertsOff,
            '21-7': w.appAlertsQuiet_21_7,
            '22-7': w.appAlertsQuiet_22_7,
            '23-8': w.appAlertsQuiet_23_8,
          }, w.settingsQuietHoursNote),
          PhoneToggle(
            w.clientSilenceReading,
            hold == 'hold',
            hold == 'hold' || hold == 'alert'
                ? (value) =>
                      save('notify.whileReading', value ? 'hold' : 'alert')
                : null,
            subtitle: w.clientSilenceReadingNote,
          ),
        ], title: w.clientInterruptions),
        PhoneGroup([
          choice('notify.reminder', w.settingsReadingReminder, {
            'off': w.appAlertsOff,
            '19:00': w.appAlertsReminder_19,
            '20:00': w.appAlertsReminder_20,
            '21:00': w.appAlertsReminder_21,
            '22:00': w.appAlertsReminder_22,
          }, w.settingsReadingReminderNote),
          if (open case final openBook?)
            PhoneRow(
              w.settingsInbox,
              onTap: () =>
                  openPreference<void>(context, Inbox(session, openBook)),
            ),
        ]),
        AlertControls(session.alerts),
      ],
    );
  }
}
