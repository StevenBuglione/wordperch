import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/remote.dart';
import 'package:wordperch_playground/reader/answers/marks.dart';
import 'package:wordperch_playground/reader/chats/stage.dart';
import 'package:wordperch_playground/reader/leaving.dart';
import 'package:wordperch_playground/reader/plugins/node.dart';
import 'package:wordperch_playground/studio/chat_preview/server.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

const _links = MethodChannel('plugins.flutter.io/url_launcher');
const _phone = Size(402, 874);

List<String> _opened(WidgetTester tester) {
  final opened = <String>[];
  tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(_links, (
    call,
  ) async {
    if (call.method == 'launch') {
      opened.add((call.arguments as Map)['url'] as String);
    }
    return true;
  });
  return opened;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets(
    'a link in an answer shows its full address before it opens',
    (tester) => PhoneTour.run(
      tester,
      (tour) async {
        final opened = _opened(tester);
        await tour.tap('Chats');
        final desk = tester
            .widget<ChatStage>(find.byType(ChatStage))
            .rooms
            .desk;
        unawaited(desk.open('link'));
        await tour.settle(20);
        await tester.tap(find.byType(SourceMark).first);
        await tour.settle();
        expect(opened, isEmpty);

        await tester.tap(find.text('Open example.org'));
        await tour.settle();
        expect(find.text('Open this address'), findsOneWidget);
        expect(find.text('https://www.example.org/tide-mills'), findsOneWidget);
        expect(opened, isEmpty);

        await tester.tap(find.text('Cancel'));
        await tour.settle();
        expect(opened, isEmpty);

        await tester.tap(find.text('Open example.org'));
        await tour.settle();
        await tester.tap(find.text('Open'));
        await tour.settle();
        expect(opened, ['https://www.example.org/tide-mills']);
      },
      screen: _phone,
      novel: SampleNovel(),
      chats: ChatPreviewState()..answered = true,
    ),
  );

  testWidgets(
    'a page handed over by the TV shows its address first',
    (tester) => PhoneTour.run(tester, (tour) async {
      final opened = _opened(tester);
      tour.session.takeHanded!(
        RemoteNow({
          'deviceId': 'tv',
          'device': 'Living room',
          'live': true,
          'handoff': {
            'id': 'h1',
            'kind': 'source',
            'title': 'The tide mill',
            'link': 'https://example.org/a/long/way?to=the-mill',
          },
        }),
      );
      await tour.settle();
      expect(
        find.text('https://example.org/a/long/way?to=the-mill'),
        findsOneWidget,
      );
      expect(opened, isEmpty);
      await tester.tap(find.text('Open'));
      await tour.settle();
      expect(opened, ['https://example.org/a/long/way?to=the-mill']);
    }, screen: _phone),
  );

  testWidgets(
    'a button drawn by a plugin shows its address first',
    (tester) => PhoneTour.run(tester, (tour) async {
      final opened = _opened(tester);
      await tour.show(
        const Scaffold(
          body: ViewPart({
            'type': 'link',
            'label': 'Your prize',
            'url': 'https://example.org/prize',
          }, null),
        ),
      );
      await tester.tap(find.text('Your prize'));
      await tour.settle();
      expect(find.text('https://example.org/prize'), findsOneWidget);
      expect(opened, isEmpty);
    }, screen: _phone),
  );

  test('only a plain web address can be opened', () {
    expect(
      '${outsideAddress(' https://example.org/a ')}',
      'https://example.org/a',
    );
    for (final refused in [
      null,
      '',
      'example.org',
      'mailto:ann@example.org',
      'javascript:alert(1)',
      'file:///etc/hosts',
      'https://bank.example@example.org/',
    ]) {
      expect(outsideAddress(refused), isNull, reason: '$refused');
    }
    expect(
      '${outsideAddress('https://ex\u0430mple.org/')}',
      isNot(contains('\u0430')),
    );
  });
}
