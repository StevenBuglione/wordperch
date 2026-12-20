import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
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
          await t.tap(button('Speak'));
          await t.pump(const Duration(milliseconds: 260));
          expect(talk.phase, TalkPhase.listening);
          expect(
            find.text(large ? 'Simulated speech' : 'Microphone on'),
            findsOneWidget,
          );
          expect(button('Stop listening').hitTestable(), findsOneWidget);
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
