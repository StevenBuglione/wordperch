import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/release.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/settings/version.dart';

import 'reader_settings_test.dart' show settings, tap;

void main() {
  test(
    'pre-release and server build comparison match the Kotlin version line',
    () {
      const w = ReaderStrings('en');
      expect(versionLabel('0.3.1'), '0.3.1 Beta');
      expect(versionLabel('1.0.0'), '1.0.0');
      const label = '0.3.1 Beta';
      expect(versionLine(w, 0, label, 100, UpdateDevice.web), (
        value: label,
        detail: 'A development build',
      ));
      for (final server in [null, 0, -1]) {
        expect(versionLine(w, 10, label, server, UpdateDevice.web), (
          value: '10',
          detail: label,
        ));
      }
      for (final server in [1, 10]) {
        expect(versionLine(w, 10, label, server, UpdateDevice.tv), (
          value: '10 · Up to date',
          detail: label,
        ));
      }
      for (final (device, action) in [
        (UpdateDevice.phone, w.optionsUpdatePhone),
        (UpdateDevice.tablet, w.optionsUpdateTablet),
        (UpdateDevice.tv, w.optionsUpdateTv),
        (UpdateDevice.web, w.optionsUpdateWeb),
      ]) {
        expect(versionLine(w, 10, label, 11, device), (
          value: '10',
          detail: w.optionsVersionNewer(11, action),
        ));
      }
    },
  );

  test(
    'public version lookup preserves the server prefix for readers and displays',
    () async {
      for (final display in [false, true]) {
        final requests = <String>[];
        const prefix = 'https://example.test:8443/library';
        final release = ReaderRelease(
          Api(
            Uri.parse('$prefix/'),
            isDisplay: display,
            client: MockClient((r) async {
              requests.add('${r.method} ${r.url}');
              return http.Response('{"version":"0.3.1","build":212}', 200);
            }),
          ),
        );
        expect(await release.serverBuild(), 212);
        expect(requests, ['GET $prefix/api/v2/release']);
        expect(release.notes.toString(), '$prefix/release-notes');
      }
    },
  );

  test(
    'unavailable, invalid and development releases cannot claim an update',
    () async {
      for (final (body, status) in [
        ('{}', 503),
        ('{"build":0}', 200),
        ('{"build":"123"}', 200),
        ('{"build":-1}', 200),
      ]) {
        final api = Api(
          Uri.parse('https://example.test'),
          client: MockClient((_) async => http.Response(body, status)),
        );
        expect(await ReaderRelease(api).serverBuild(), isNull);
      }
    },
  );

  for (final d in Display.values) {
    testWidgets(
      '${d.name} About shows the host and version without a browser link on TV',
      (t) async {
        await settings(t, d);
        await tap(t, 'About');
        final version = find.text('Version');
        await t.ensureVisible(version);
        await t.pumpAndSettle();
        expect(version, findsOneWidget);
        expect(find.text('example.test'), findsOneWidget);
        expect(
          find.text('Release notes'),
          d.couch ? findsNothing : findsOneWidget,
        );
        if (d.couch) {
          expect(
            find.textContaining('WordPerch $appLabel, connected to'),
            findsOneWidget,
          );
        }
        if (appBuild == 0) {
          expect(find.text('A development build'), findsOneWidget);
        }
        if (appBuild == 201) {
          expect(find.textContaining('(build 202)'), findsOneWidget);
        }
      },
    );
  }

  testWidgets(
    'narrow sign-in keeps the full server visible and allows changing it',
    (t) async {
      var changed = false;
      const host = 'reading.example.test:8443';
      await t.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SizedBox(
              width: 294,
              child: MediaQuery(
                data: const MediaQueryData(textScaler: TextScaler.linear(1.5)),
                child: SignInServer(
                  host,
                  compact: true,
                  change: () => changed = true,
                ),
              ),
            ),
          ),
        ),
      );
      expect(find.text(host), findsOneWidget);
      expect(find.text('WordPerch $appLabel'), findsOneWidget);
      await t.tap(find.text('Change'));
      expect(changed, isTrue);
    },
  );
}
