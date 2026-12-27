import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/alerts/alerts.dart';
import 'package:wordperch_playground/data/alerts/device.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/alert_words.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/settings/phone_notifications.dart';
import 'package:wordperch_playground/reader/settings/phone_rows.dart';

import 'support/phone_tour.dart';

class _Device implements AlertDevice {
  _Device({required this.localReminders});
  @override
  final bool localReminders;
  int asked = 0;
  @override
  String get form => localReminders ? 'phone' : 'computer';
  @override
  String get name => 'Synthetic';
  @override
  AlertRoute get route => AlertRoute.push;
  @override
  bool get background => false;
  @override
  int get slackSeconds => 0;
  @override
  Future<bool> allow() async {
    asked++;
    return false;
  }

  @override
  Future<void> show(String tag, String title, String body) async {}
  @override
  Future<void> reminders(List<int> times, String title, String body) async {}
  @override
  Future<Json?> subscribe(Json config) async => null;
  @override
  Future<void> unsubscribe() async {}
  @override
  Future<void> watch(bool enabled) async {}
}

class _Session extends LibrarySession {
  _Session(LibrarySession from, this.host) : super(from.access, from.reader);
  final _Device host;
  late final _alerts = DeviceAlerts(
    account,
    reader.id,
    wording: reminderWords,
    locate: () async => host,
    read: (_) async => {},
    write: (_) async {},
  );
  @override
  DeviceAlerts get alerts => _alerts;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  const note =
      'Comes from the app on your phone or tablet, if alerts are on there.';
  for (final (window, here) in const [
    (Size(402, 874), true),
    (Size(1194, 834), true),
    (Size(402, 874), false),
    (Size(1440, 900), false),
  ]) {
    testWidgets('the reminder says who gives it at $window, here: $here', (
      tester,
    ) async {
      var kept = 'off';
      await PhoneTour.run(
        tester,
        screen: window,
        replies: {
          'me/preferences': (http.BaseRequest request) {
            if (request is http.Request && request.method == 'PUT') {
              final sent = jsonDecode(request.body) as Json;
              kept = (sent['values'] as Json)['notify.reminder'] as String;
            }
            return http.Response(
              jsonEncode({
                'values': {'notify.reminder': kept},
              }),
              200,
            );
          },
        },
        (tour) async {
          final host = _Device(localReminders: here);
          final session = _Session(tour.session, host);
          await session.alerts.start();
          await tour.show(PhoneNotificationsPage(session));
          final row = find.byWidgetPredicate(
            (w) => w is PhoneToggle && w.title == 'Daily reading reminder',
          );
          PhoneToggle toggle() => tester.widget<PhoneToggle>(row);
          expect(toggle().value, isFalse);
          expect(toggle().subtitle, here ? null : note);
          await tester.tap(row);
          await tour.settle();
          expect(toggle().value, isTrue);
          expect(kept, '20:00', reason: 'The person keeps it, not the device');
          expect(toggle().subtitle, here ? '8 PM' : '8 PM\n$note');
          expect(host.asked, here ? 1 : 0);
          session.dispose();
          await tour.settle(40);
        },
      );
    });
  }
}
