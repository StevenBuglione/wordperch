import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/text_anchor.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';
import 'package:wordperch_playground/reader/voice/phone_talk.dart';
import 'package:wordperch_playground/reader/voice/talk.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'reader_voice_test.dart' show Socket, Device;
import 'review_test.dart' show button;

void main() {
  test('Voice preview respects visible text and chapter markup', () {
    const text = 'Chapter 1\n\nBy the river. Far away.';
    expect(
      voiceExcerpt(text, (start: 0, end: text.length), firstBody: 11),
      'By the river.',
    );
    expect(voiceExcerpt(text, (start: 14, end: 17), firstBody: 11), 'the');
    expect(voiceExcerpt(text, (start: 12, end: 100), firstBody: 11), isNull);
    expect(voiceExcerpt('📚', (start: 1, end: 2), firstBody: 0), isNull);
  });

  testWidgets(
    'Talk from a selection keeps the draft and checks its anchor again before opening',
    (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = const Size(402, 874);
      addTearDown(t.view.reset);
      final audio = Device(), wire = Socket();
      final api = fixture(
        intercept: (r) async => r.url.path.endsWith('/voice')
            ? http.Response('{"account":"Studio","available":true}', 200)
            : null,
      );
      addTearDown(api.close);
      var starts = 0;
      await t.pumpWidget(
        VoiceScope((account) {
          starts++;
          return Conversation(
            () async => wire,
            audio,
            account,
            simulated: true,
          );
        }, child: ReaderApplication(api)),
      );
      await t.pumpAndSettle();
      await click(t, 'Continue reading');
      final page = t.widget<PageBody>(find.byType(PageBody));
      final source = page.reader.text;
      final at = (page.reader.href, page.reader.offset);
      const picked = 'book lies open';
      final start = source.indexOf(picked);
      expect(start, greaterThan(0));
      page.ask!(picked, false, (start: start, end: start + picked.length));
      await t.pumpAndSettle();
      await t.enterText(find.byType(TextField).last, 'Unsent thought');
      await t.pumpAndSettle();
      await click(t, 'Selected passage');
      expect(starts, 0);
      await click(t, 'Talk about this passage');
      wire.emit('connected');
      await t.pumpAndSettle();
      expect(starts, 1);
      expect(audio.capture, isNull);
      expect((wire.sent.single as Map)['offset'], start);
      expect(t.widget<PhoneTalk>(find.byType(PhoneTalk)).excerpt, picked);
      final quote = find.descendant(
        of: find.byType(PhoneTalk),
        matching: find.text('“$picked”'),
      );
      final position = t.getTopLeft(quote);
      final mic = t.getCenter(button('Speak'));
      await t.tapAt(mic);
      await t.pump(const Duration(milliseconds: 250));
      expect(t.getCenter(button('Stop listening')), mic);
      await t.tapAt(mic);
      await t.pumpAndSettle();
      expect(t.getCenter(button('Speak')), mic);
      await t.tapAt(mic);
      await t.pump();
      wire.emit('heard', text: 'What changed?', done: true);
      await t.pump();
      expect(t.getCenter(button('Stop')), mic);
      wire.emit('answer', text: 'A bridge');
      await t.pump();
      await t.tapAt(mic);
      await t.pumpAndSettle();
      expect(find.textContaining('A bridge'), findsOneWidget);
      expect(t.getTopLeft(quote), position);
      await t.tap(button('End conversation'));
      await t.pump();
      expect(audio.releases, 1);
      await t.pump(const Duration(milliseconds: 55));
      expect(
        find.descendant(
          of: find.byType(PhoneTalk),
          matching: find.byType(TextField),
        ),
        findsOneWidget,
      );
      await t.pumpAndSettle();
      expect(find.text('Unsent thought'), findsOneWidget);
      expect((page.reader.href, page.reader.offset), at);
      await click(t, 'Selected passage');
      page.reader.text = 'Replaced chapter';
      await click(t, 'Talk about this passage');
      expect(starts, 1);
      expect(find.byType(PhoneTalk), findsNothing);
      page.reader.text = source;
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  for (final d in [Display.phone, Display.landscape]) {
    for (final large in [false, true]) {
      testWidgets(
        'Passage conversation on ${d.name}, keyboard, interruption and dismissal at ${large ? 200 : 100}% text',
        (t) async {
          t.view.devicePixelRatio = 1;
          t.view.physicalSize = Size(d.w, d.h);
          t.view.padding = FakeViewPadding(
            top: d.top,
            bottom: d.bottom,
            left: d.side,
            right: d.side,
          );
          addTearDown(t.view.reset);
          final audio = Device(), wire = Socket();
          final talk = Conversation(
            () async => wire,
            audio,
            'Synthetic sample',
            simulated: large,
          );
          final api = fixture(
            intercept: (r) async => r.url.path.endsWith('/voice')
                ? http.Response(
                    '{"account":"Synthetic sample","available":true}',
                    200,
                  )
                : null,
          );
          addTearDown(api.close);
          await t.pumpWidget(
            VoiceScope((_) => talk, child: ReaderApplication(api)),
          );
          await t.pumpAndSettle();
          await click(t, 'Continue reading');
          final reader = t.widget<PageBody>(find.byType(PageBody)).reader;
          final before = (reader.href, reader.offset);
          await click(t, 'Reading mode');
          await click(t, 'Talk');
          wire.emit('connected');
          await t.pumpAndSettle();
          expect(audio.capture, isNull);
          expect(find.byType(PhoneTalk), findsOneWidget);
          expect(find.text('This book only'), findsOneWidget);
          if (large) {
            t.platformDispatcher.textScaleFactorTestValue = 2;
            addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
            await t.pumpAndSettle();
          }
          if (large && d == Display.phone) {
            final warning = find.textContaining('Your microphone stays off');
            final input = find.byType(TextField).last;
            expect(
              t.getTopLeft(warning).dy,
              greaterThan(t.getBottomLeft(input).dy),
            );
            expect(
              t.getBottomLeft(warning).dy,
              lessThanOrEqualTo(d.h - d.bottom),
            );
          }
          await click(t, 'Text only');
          expect(talk.spoken, isFalse);
          final field = find.byType(TextField).last;
          await t.enterText(field, 'What happened?');
          t.view.viewInsets = FakeViewPadding(bottom: d.short ? 226 : 320);
          await t.pumpAndSettle();
          expect(button('End conversation').hitTestable(), findsOneWidget);
          expect(button('Send').hitTestable(), findsOneWidget);
          await t.tap(button('Send'));
          await t.pump();
          wire.emit(
            'answer',
            text: 'He retraced his steps. ' * 70 + 'At last.',
            done: true,
          );
          t.view.resetViewInsets();
          await t.pumpAndSettle();
          expect(talk.lines.length, 2);
          expect(find.textContaining('At last.'), findsOneWidget);
          expect(audio.capture, isNull);
          await click(t, 'Spoken answers');
          final mic = t.getCenter(button('Speak'));
          await t.tap(button('Speak'));
          await t.pump(const Duration(milliseconds: 260));
          expect(talk.phase, TalkPhase.listening);
          expect(
            find.text(large ? 'Simulated speech' : 'Microphone on'),
            findsOneWidget,
          );
          expect(button('Stop listening').hitTestable(), findsOneWidget);
          if (d == Display.phone) {
            expect(t.getCenter(button('Stop listening')), mic);
          }
          await click(t, 'Stop listening');
          expect(talk.phase, TalkPhase.ready);
          expect(talk.lines.length, 2);
          await t.tap(button('Speak'));
          await t.pump(const Duration(milliseconds: 250));
          t.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
          t.binding.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
          await t.pumpAndSettle();
          expect(talk.phase, TalkPhase.paused);
          t.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
          t.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
          await t.pumpAndSettle();
          await click(t, 'Continue');
          if (large) {
            await click(t, 'End conversation');
          } else {
            final top = t.getRect(find.byType(PhoneTalk)).topCenter;
            await t.flingFrom(
              top + const Offset(0, 12),
              const Offset(0, 500),
              1600,
            );
            await t.pumpAndSettle();
          }
          expect(find.byType(PhoneTalk), findsNothing);
          expect(talk.lines, isEmpty);
          expect(audio.releases, 1);
          expect((reader.href, reader.offset), before);
          await t.pumpWidget(const SizedBox.shrink());
        },
      );
    }
  }
}
