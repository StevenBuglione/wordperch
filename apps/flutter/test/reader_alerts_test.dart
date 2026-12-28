import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/alerts/alerts.dart';
import 'package:wordperch_playground/data/alerts/device.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart' show InboxItem;
import 'package:wordperch_playground/data/reader_account.dart';
import 'package:wordperch_playground/domain/alert_policy.dart';
import 'package:wordperch_playground/reader/alert_words.dart';

News item(int at, {String kind = 'book', bool read = false}) => News(
  InboxItem.fromJson({
    'id': '$at',
    'kind': kind,
    'title': 'New',
    'body': 'A book',
    'at': at,
    'unread': !read,
  }),
);

class _Phone implements AlertDevice {
  @override
  String get name => 'Synthetic';
  @override
  String get form => 'phone';
  @override
  AlertRoute get route => AlertRoute.push;
  @override
  bool get background => true;
  @override
  bool get localReminders => true;
  @override
  int get slackSeconds => 600;
  bool permission = true;
  int prompts = 0, unsubscribed = 0;
  List<int> due = [];
  String reminder = '';
  bool watching = false;
  List<String> shown = [];
  Completer<void>? delayed;
  final subscribed = Completer<void>();
  @override
  Future<bool> allow() async {
    prompts++;
    return permission;
  }

  @override
  Future<void> show(String tag, String title, String body) async {
    shown.add(tag);
  }

  @override
  Future<void> reminders(List<int> times, String title, String body) async {
    due = times;
    reminder = body;
  }

  @override
  Future<Json?> subscribe(Json config) async {
    if (!subscribed.isCompleted) subscribed.complete();
    await delayed?.future;
    return {'transport': 'relay', 'endpoint': 'test'};
  }

  @override
  Future<void> unsubscribe() async {
    unsubscribed++;
  }

  @override
  Future<void> watch(bool enabled) async {
    watching = enabled;
  }
}

void main() {
  test('routing, overnight quiet hours, held news and unread cutoffs', () {
    final prefs = {
      'alerts.seen': '9',
      'alerts.device': 'on',
      'alerts.pref.notify.newBooks': 'phone',
      'alerts.pref.notify.admin': 'every',
    };
    final phone = AlertPolicy('phone', prefs),
        tablet = AlertPolicy('tablet', prefs);
    expect(phone.routed, {'book', 'books', 'admin', 'reply'});
    expect(tablet.routed, {'admin', 'reply'});
    for (final form in ['phone', 'tablet', 'computer']) {
      expect(
        AlertPolicy(form, {
          ...prefs,
          'alerts.pref.notify.newBooks': 'every',
        }).routed,
        {'book', 'books', 'admin', 'reply'},
      );
    }
    for (final hour in [0, 6, 22, 23]) {
      expect(phone.held(reading: false, hour: hour), isTrue);
    }
    for (final hour in [7, 15, 21]) {
      expect(phone.held(reading: false, hour: hour), isFalse);
    }
    final items = [
      item(9),
      for (final n in [12, 10, 11, 13]) item(n),
      item(14, kind: 'xray'),
      item(15, read: true),
    ];
    expect(tablet.fresh(items, reading: false, hour: 12), isNull);
    final held = phone.fresh(items, reading: true, hour: 12)!;
    expect(held.seen, 13);
    expect(held.show, isEmpty);
    prefs['alerts.pref.notify.whileReading'] = 'alert';
    expect(phone.fresh(items, reading: true, hour: 12)!.show.map((n) => n.at), [
      11,
      12,
      13,
    ]);
  });
  test(
    'local reminders skip today, preserve Android slack and avoid duplicate reminders',
    () {
      final prefs = {
        'alerts.device': 'on',
        'alerts.pref.notify.reminder': '21:00',
      };
      final policy = AlertPolicy('phone', prefs);
      const nine = 21 * 3600 - 330 * 60;
      List<int> due(int now, [int slack = 0]) =>
          policy.reminders(now: now, offsetMinutes: 330, slackSeconds: slack);
      expect(due(nine - 60).length, 7);
      expect(due(nine - 60).first, nine);
      expect(due(nine + 1).first, nine + 86400);
      expect(due(nine + 300, 600).first, nine + 305);
      expect(due(nine + 600, 600).first, nine + 86400);
      prefs['alerts.readDay'] = '0';
      expect(due(nine - 60).first, nine + 86400);
      prefs.remove('alerts.readDay');
      prefs['alerts.remindedDay'] = '0';
      expect(due(nine + 60, 600).first, nine + 86400);
      expect(
        AlertPolicy('computer', prefs).reminders(now: 0, offsetMinutes: 0),
        isEmpty,
      );
      prefs['alerts.device'] = 'off';
      expect(due(0), isEmpty);
    },
  );
  final noon = DateTime.utc(2026, 6, 1, 12);
  var now = noon;
  final seconds = now.millisecondsSinceEpoch ~/ 1000;
  late List<http.Request> calls;
  late _Phone phone;
  late Values local;
  late DeviceAlerts alerts;
  late Api api;
  var preferencesFail = false;
  void create({bool tv = false}) {
    now = noon;
    preferencesFail = false;
    calls = [];
    local = {'push.device': 'prior-device'};
    phone = _Phone();
    api = Api(
      Uri.parse('https://reader.invalid'),
      isDisplay: tv,
      client: MockClient((r) async {
        calls.add(r);
        if (preferencesFail && r.url.path.endsWith('preferences')) {
          return http.Response('{}', 503);
        }
        return http.Response(
          jsonEncode(
            r.url.path.endsWith('preferences')
                ? {
                    'values': {
                      'notify.newBooks': 'phone',
                      'notify.reminder': '21:00',
                    },
                  }
                : {'relay': true, 'sent': true},
          ),
          200,
        );
      }),
    );
    alerts = DeviceAlerts(
      ReaderAccount(api),
      'reader',
      wording: reminderWords,
      locate: () async => phone,
      clock: () => now,
      read: (keys) async => Map.of(local),
      write: (edits) async {
        for (final e in edits.entries) {
          if (e.value == null) {
            local.remove(e.key);
          } else {
            local[e.key] = e.value!;
          }
        }
      },
    );
    addTearDown(() {
      alerts.dispose();
      api.close();
    });
  }

  test('a reminder never names a book someone else was reading', () async {
    create();
    local.addAll({
      'alerts.device': 'on',
      'alerts.reader': 'https://reader.invalid.reader.ann',
      'alerts.book': 'The Lantern',
      'alerts.readDay': '1',
    });
    await alerts.start();
    expect(phone.reminder, 'Your library is waiting.');
    expect(local.containsKey('alerts.readDay'), isFalse);
    await alerts.opened('The Harbor');
    expect(phone.reminder, 'Pick up The Harbor where you left off.');
    expect(local['alerts.reader'], 'https://reader.invalid.reader.reader');
  });
  for (final (whose, reminder) in [
    (null, '18:00'),
    ('https://reader.invalid.reader.ann', null),
  ]) {
    test('${whose ?? 'no name'} leaves reminder choice $reminder', () async {
      create();
      preferencesFail = true;
      local.addAll({
        'alerts.device': 'on',
        'alerts.reader': ?whose,
        'alerts.pref.notify.reminder': '18:00',
        'alerts.book': 'The Lantern',
        'alerts.readDay': '1',
        'alerts.remindedDay': '1',
      });
      await alerts.start();
      expect(local['alerts.pref.notify.reminder'], reminder);
      expect(local['alerts.reader'], 'https://reader.invalid.reader.reader');
      for (final key in ['book', 'readDay', 'remindedDay']) {
        expect(local.containsKey('alerts.$key'), isFalse);
      }
      expect(phone.reminder, isNot(contains('The Lantern')));
    });
  }
  test(
    'permission first, no old notifications and removal on sign-out',
    () async {
      create();
      await alerts.start();
      expect(phone.prompts, 0);
      phone.permission = false;
      expect(await alerts.enable(true), isFalse);
      expect(local.containsKey('alerts.seen'), isFalse);
      phone.permission = true;
      expect(await alerts.enable(true), isTrue);
      expect(phone.due.first, seconds + 9 * 3600);
      expect(alerts.status, 'on');
      final registration = calls.singleWhere((r) => r.method == 'PUT');
      expect(registration.url.path, '/api/v2/me/push/prior-device');
      expect(jsonDecode(registration.body), {
        'form': 'phone',
        'name': 'Synthetic',
        'transport': 'relay',
        'endpoint': 'test',
        'utcOffsetMinutes': 0,
      });
      expect(await alerts.test(), isTrue);
      await alerts.raise([item(seconds - 1), item(seconds), item(seconds + 1)]);
      expect(phone.shown, ['${seconds + 1}']);
      await alerts.opened('The Lantern');
      expect(phone.due.first, seconds + 33 * 3600);
      await alerts.raise([item(seconds + 2)]);
      alerts.reading = false;
      await alerts.raise([item(seconds + 2)]);
      expect(phone.shown.length, 1);
      await alerts.forget();
      expect(calls.last.method, 'DELETE');
      expect(phone.due, isEmpty);
      expect(phone.unsubscribed, 1);
      expect(local.containsKey('push.registered'), isFalse);
      expect(local.containsKey('alerts.book'), isFalse);
    },
  );
  test(
    'a delayed subscription cannot register after sign-out begins',
    () async {
      create();
      local['alerts.device'] = 'on';
      phone.delayed = Completer<void>();
      final starting = alerts.start();
      await phone.subscribed.future;
      final leaving = alerts.forget();
      phone.delayed!.complete();
      await Future.wait([starting, leaving]);
      expect(calls.every((r) => r.method == 'GET'), isTrue);
      expect(phone.unsubscribed, 1);
      expect(phone.due, isEmpty);
    },
  );
  test('the server is told the language again when it changes', () async {
    create();
    await alerts.start();
    await alerts.enable(true);
    Iterable<String?> languages() => calls
        .where((r) => r.method == 'PUT')
        .map((r) => r.headers['Accept-Language']);
    expect(languages(), [null]);
    alerts.account.api.language = 'es';
    await alerts.languageChanged();
    expect(languages(), [null, 'es']);
    expect(local['alerts.language'], 'es');
    await alerts.account.inbox().then((_) {}, onError: (_) {});
    expect(calls.last.url.path, '/api/v2/me/inbox');
    expect(calls.last.headers['Accept-Language'], 'es');
  });
  test('every start tells the server the language, changed or not', () async {
    create();
    local.addAll({
      'alerts.device': 'on',
      'alerts.reader': 'https://reader.invalid.reader.reader',
      'alerts.language': 'es',
      'push.registered': '1',
      'push.state': 'on',
    });
    alerts.account.api.language = 'es';
    await alerts.start();
    final registration = calls.singleWhere((r) => r.method == 'PUT');
    expect(registration.url.path, '/api/v2/me/push/prior-device');
    expect(registration.headers['Accept-Language'], 'es');
  });
  test(
    'coming back registers again once a day, and only if it is on',
    () async {
      create();
      Iterable<http.Request> registrations() =>
          calls.where((r) => r.method == 'PUT');
      await alerts.returned();
      await alerts.start();
      calls.clear();
      now = noon.add(const Duration(days: 1));
      await alerts.returned();
      expect(calls, isEmpty, reason: 'notifications are off');
      await alerts.enable(true);
      calls.clear();
      await alerts.returned();
      expect(calls, isEmpty, reason: 'it registered today');
      now = noon.add(const Duration(days: 2));
      alerts.account.api.language = 'es';
      await alerts.returned();
      await alerts.returned();
      expect(registrations().single.headers['Accept-Language'], 'es');
    },
  );
  test('returning from a background notification does not repeat it', () async {
    create();
    await alerts.start();
    await alerts.enable(true);
    local['alerts.seen'] = '${seconds + 3}';
    await alerts.raise([item(seconds + 1), item(seconds + 3)]);
    expect(phone.shown, isEmpty);
    await alerts.raise([item(seconds + 3), item(seconds + 4)]);
    expect(phone.shown, ['${seconds + 4}']);
    expect(local['alerts.seen'], '${seconds + 4}');
  });
  test('paired TVs never subscribe, poll or request permission', () async {
    create(tv: true);
    await alerts.start();
    expect(await alerts.enable(true), isFalse);
    await alerts.forget();
    expect(phone.prompts, 0);
    expect(phone.due, isEmpty);
    expect(calls, isEmpty);
  });
}
