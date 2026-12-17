import 'dart:async';
import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/personal.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/intelligence/departure.dart';
import 'package:wordperch_playground/reader/intelligence/departure_scan.dart';
import 'package:wordperch_playground/reader/intelligence/device_capabilities.dart';

void main() {
  test(
    'departure distinguishes reminders and unknown slots from signed out, without retained choices',
    () async {
      final accounts = PersonalAccounts((path, command) async {
        expect(command['action'], 'STATUS');
        if (command['provider'] == 'OPENROUTER') {
          return '{"state":"SIGNED_OUT","notice":"CHECK_KEYS"}';
        }
        return switch (command['slot']) {
          1 => '{"state":"UNKNOWN"}',
          2 => '{"state":"PLAN","preferredModel":"One"}',
          _ => '{"state":"SIGNED_OUT"}',
        };
      });
      final rows = await reviewAccounts(accounts, 'r');
      expect(rows.map((r) => r.label), [
        'Couldn’t check this device',
        'Plan connected',
        'Review keys',
      ]);
      expect(rows.map((r) => r.slot), [1, 2, 0]);
      expect(rows.toString(), isNot(contains('One')));
      expect(
        await reviewAccounts(
          PersonalAccounts((_, _) async => fail('command'), sampleOnly: true),
          'r',
        ),
        isEmpty,
      );
    },
  );

  testWidgets(
    'three seconds covers the entire scan even if one status is stuck',
    (t) async {
      int sent = 0;
      final wait = Completer<String?>();
      final accounts = PersonalAccounts((_, _) async {
        sent++;
        return wait.future;
      });
      final scan = reviewAccounts(accounts, 'r');
      await t.pump(const Duration(seconds: 3));
      final rows = await scan;
      expect(rows.length, 4);
      expect(
        rows.every((i) => i.label == 'Couldn’t check this device'),
        isTrue,
      );
      wait.complete('{"state":"SIGNED_OUT"}');
      await t.pump();
      expect(sent, 1);
    },
  );

  testWidgets(
    'connection limits distinguish approved highlights from model support',
    (t) async {
      for (final provider in PersonalProvider.values) {
        for (final passages in [false, true]) {
          await t.pumpWidget(
            MaterialApp(
              home: Scaffold(
                body: DeviceCapabilities(
                  provider,
                  passages: passages,
                  key: UniqueKey(),
                ),
              ),
            ),
          );
          await t.pumpAndSettle();
          await t.tap(find.text('Model capabilities'));
          await t.pumpAndSettle();
          if (provider == PersonalProvider.openrouter) {
            expect(find.text('Recorded audio'), findsOneWidget);
            expect(find.text('Off'), findsOneWidget);
          } else if (passages) {
            expect(find.text('Ask every time'), findsOneWidget);
            expect(find.text('Explain highlights'), findsOneWidget);
            expect(find.text('Unavailable'), findsNWidgets(2));
          } else {
            expect(find.text('Unsupported'), findsOneWidget);
            expect(find.text('Input only'), findsOneWidget);
          }
        }
      }
    },
  );

  for (final d in Display.values.where((v) => !v.couch)) {
    testWidgets(
      '${d.name} review stays open after removal and never offers a fresh connection',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        addTearDown(t.view.reset);
        bool connected = true;
        final sent = <String>[];
        final accounts = PersonalAccounts((path, command) async {
          final action = command['action'] as String;
          sent.add(action);
          if (action == 'REVOKE') connected = false;
          return jsonEncode({
            'state': connected && command['slot'] == 2 ? 'PLAN' : 'SIGNED_OUT',
          });
        });
        bool? departed;
        await t.pumpWidget(
          MaterialApp(
            home: Builder(
              builder: (c) => Scaffold(
                body: TextButton(
                  onPressed: () async {
                    departed = await showGeneralDialog<bool>(
                      context: c,
                      pageBuilder: (_, a, b) =>
                          AccountReview(accounts, 'r', Departure.signOut),
                    );
                  },
                  child: const Text('Leave'),
                ),
              ),
            ),
          ),
        );
        Future<void> tap(String label) async {
          final view = find.text(label);
          await t.ensureVisible(view);
          await t.pumpAndSettle();
          await t.tap(view);
          await t.pumpAndSettle();
        }

        await tap('Leave');
        await tap('ChatGPT · Account 3');
        expect(find.text('Preferred model'), findsNothing);
        expect(find.text('Account 3 · Switch or add'), findsNothing);
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
        expect(departed, isNull);
        await tap('ChatGPT · Account 3');
        await tap('Sign out and revoke');
        expect(find.text('Continue with ChatGPT'), findsNothing);
        await tap('Back to accounts');
        expect(find.textContaining('No remaining connections'), findsOneWidget);
        expect(departed, isNull);
        await tap('Cancel');
        expect(departed, isFalse);
        await tap('Leave');
        expect(departed, isTrue);
        expect(sent.where((x) => x != 'STATUS'), ['REVOKE']);
      },
    );
  }
}
