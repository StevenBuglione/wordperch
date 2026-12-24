import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/domain/server_glance.dart';
import 'package:wordperch_playground/reader/server/settings_list.dart';

import 'support/phone_tour.dart';

final _today = DateUtils.dateOnly(DateTime.now());
final _noon = _today.add(const Duration(hours: 12));

int _seconds(DateTime at) => at.millisecondsSinceEpoch ~/ 1000;

Json _alert(String kind, {String name = ''}) => {
  'id': kind,
  'kind': kind,
  'since': _seconds(_noon),
  'name': name,
  'action': null,
};

Json _glance({
  DateTime? last,
  DateTime? next,
  int missed = 0,
  int invited = 0,
  int? folders,
  int? offset,
  List<Json> alerts = const [],
  List<Json> aside = const [],
}) => {
  'alerts': alerts,
  'setAside': aside,
  'messages': 2,
  'devices': 2,
  'people': 5,
  'invited': invited,
  'books': 1284,
  'musicFolders': folders,
  'plugins': 3,
  'backups': {
    'running': false,
    'last': last == null ? null : _seconds(last),
    'next': next == null ? null : _seconds(next),
    'missedNights': missed,
  },
  'clock': {
    'now': _seconds(_noon),
    'zone': null,
    'offset': offset ?? _noon.timeZoneOffset.inSeconds,
  },
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  final threeTen = _today.add(const Duration(hours: 3, minutes: 10));
  final tonight = _today.add(const Duration(days: 1, hours: 2));

  Future<void> visit(
    WidgetTester tester,
    Map<String, Object> replies,
    Future<void> Function(PhoneTour tour) body, {
    List<String> path = const ['admin'],
  }) => PhoneTour.run(
    tester,
    body,
    screen: const Size(402, 1800),
    path: path,
    replies: {
      'GET admin/setup': {
        'finished': true,
        'dismissed': true,
        'steps': <Object>[],
      },
      ...replies,
    },
  );

  testWidgets('one answer fills the front page', (tester) async {
    final asked = <String>[];
    await visit(
      tester,
      {
        'GET admin/glance': _glance(last: threeTen, invited: 1),
        '*': (http.BaseRequest request) {
          asked.add(request.url.path.split('/v2/').last);
          return null;
        },
      },
      (tour) async {
        expect(find.text('Backed up last night at 3:10 AM.'), findsOneWidget);
        expect(find.text('5 people, 1 invited'), findsOneWidget);
        expect(find.text('1,284 books'), findsOneWidget);
        expect(find.text('Last night'), findsOneWidget);
        for (final part in [
          'admin/alerts',
          'admin/backups',
          'admin/feedback',
        ]) {
          expect(asked, isNot(contains(part)));
        }
      },
    );
  });

  testWidgets('a server in another time zone gets a date, not last night', (
    tester,
  ) async {
    final elsewhere = _noon.timeZoneOffset.inSeconds + 3 * 3600;
    await visit(
      tester,
      {'GET admin/glance': _glance(last: threeTen, offset: elsewhere)},
      (tour) async {
        expect(find.textContaining('ast night'), findsNothing);
        expect(find.textContaining('Last backup: Today'), findsOneWidget);
      },
    );
  });

  testWidgets('a new server says when its first backup comes', (tester) async {
    await visit(tester, {'GET admin/glance': _glance(next: tonight)}, (
      tour,
    ) async {
      expect(find.text('First one tonight'), findsOneWidget);
    });
  });

  testWidgets('a backup that failed is not called last night', (tester) async {
    await visit(
      tester,
      {
        'GET admin/glance': _glance(
          last: threeTen,
          alerts: [
            {
              'id': 'backup_failed',
              'kind': 'backup_failed',
              'since': _seconds(_noon),
              'name': '',
              'action': 'back_up',
            },
          ],
        ),
      },
      (tour) async {
        expect(find.text('Didn’t finish'), findsOneWidget);
        expect(find.text('Last night'), findsNothing);
      },
    );
  });

  testWidgets('an older server is asked piece by piece', (tester) async {
    await visit(
      tester,
      {
        'GET admin/glance': () => http.Response('{}', 404),
        'GET admin/alerts': {'alerts': <Object>[], 'setAside': <Object>[]},
      },
      (tour) async {
        expect(find.text('Everything’s fine'), findsOneWidget);
        expect(find.text('2 people'), findsOneWidget);
      },
    );
  });

  testWidgets('Backups says when the next one comes and what was missed', (
    tester,
  ) async {
    await visit(
      tester,
      {
        'GET admin/glance': _glance(last: threeTen, next: tonight, missed: 2),
        'GET admin/backups': {
          'nightly': true,
          'backups': [
            {
              'name': 'one',
              'origin': 'nightly',
              'at': _seconds(threeTen),
              'bytes': 214000000,
            },
          ],
        },
      },
      (tour) async {
        await tour.tap('Backups');
        expect(find.text('Backed up last night'), findsOneWidget);
        expect(find.text('At 3:10 AM.'), findsOneWidget);
        expect(
          find.text('2 nights without a backup. The next one is tonight.'),
          findsOneWidget,
        );
      },
    );
  });

  final records = {
    'problems': [
      for (var i = 1; i < 4; i++)
        {
          'id': i,
          'text': 'The app closed unexpectedly $i',
          'kind': 'device_crash',
          'severity': 'error',
          'count': 1,
          'first': _seconds(_noon) * 1000,
          'last': _seconds(_noon) * 1000,
        },
    ],
    'timings': <Object>[],
    'records': 3,
    'bytes': 10,
    'paused': false,
    'developmentReaders': <Object>[],
  };
  final disk = _alert('disk_full', name: '4 GB');
  final update = _alert('server_update', name: '0.2.0');

  for (final (name, alerts, aside, open) in [
    ('nothing is open', <Json>[], <Json>[], 0),
    ('a new version waits', [update], <Json>[], 0),
    ('one is open', [disk], <Json>[], 1),
    ('one is set aside', <Json>[], [disk], 1),
    ('two are open', [disk], [_alert('copy_failed')], 2),
    ('only an update is set aside', <Json>[], [update], 0),
  ]) {
    testWidgets('header and Problems agree when $name', (tester) async {
      await visit(
        tester,
        {
          'GET admin/glance': _glance(
            last: threeTen,
            alerts: alerts,
            aside: aside,
          ),
          'GET admin/alerts': {'alerts': alerts, 'setAside': aside},
          'GET admin/diagnostics': records,
        },
        (tour) async {
          final row = tester.widget<SettingsLine>(
            find.widgetWithText(SettingsLine, 'Problems'),
          );
          expect(row.value, open == 0 ? 'None' : '$open');
          final calm = find.text('Everything’s fine').evaluate().isNotEmpty;
          expect(calm, alerts.isEmpty && open == 0);
          final rest = find.text('Everything else is fine').evaluate();
          expect(rest.isNotEmpty, alerts.isEmpty && open > 0);
          await tour.tap('Problems');
          expect(
            find.text('Open now'),
            open == 0 ? findsNothing : findsOneWidget,
          );
          expect(find.text('Last 14 days'), findsOneWidget);
          expect(find.text('The app closed unexpectedly 1'), findsOneWidget);
        },
      );
    });
  }

  for (final (names, said) in [
    (['Pia'], 'Pia hasn’t used their invitation yet.'),
    ([''], '1 invitation hasn’t been used yet.'),
    (['Pia', 'Sol'], '2 invitations haven’t been used yet.'),
  ]) {
    testWidgets('People says who has not come yet: $said', (tester) async {
      await visit(
        tester,
        {
          'GET admin/glance': _glance(invited: names.length),
          'GET admin/readers': {
            'readers': [
              for (final name in ['Ada', 'Ben'])
                {
                  'id': name,
                  'name': name,
                  'active': true,
                  'signedIn': true,
                  'role': 'reader',
                  'devices': <Object>[],
                  'credentials': <Object>[],
                },
            ],
            'invited': names,
          },
        },
        (tour) async {
          await tour.tap('People');
          expect(find.text(said), findsOneWidget);
          expect(find.text('Invite someone'), findsOneWidget);
          final devices = tester.widget<SettingsLine>(
            find.widgetWithText(SettingsLine, 'Devices that open Your server'),
          );
          expect(devices.value, '2');
        },
      );
    });
  }

  test('tonight is only the coming night', () {
    bool tells(DateTime next) =>
        ServerNights.from(_glance(next: next)).nextTonight;
    expect(tells(tonight), isTrue);
    expect(tells(_noon), isFalse);
    expect(tells(tonight.add(const Duration(days: 1))), isFalse);
  });
}
