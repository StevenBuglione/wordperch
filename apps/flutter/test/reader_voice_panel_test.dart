import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';
import 'package:wordperch_playground/reader/voice/panel.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'reader_voice_test.dart' show Device, Socket, at, homeVoice, offered;
import 'review_test.dart' show button;

void main() {
  for (final d in Display.values) {
    testWidgets('Talk availability and input on ${d.name}', (t) async {
      addTearDown(t.view.reset);
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      var asks = 0;
      final api = fixture(
        tv: d.couch,
        intercept: (req) async {
          if (!req.url.path.endsWith('/voice/agents')) return null;
          asks++;
          return offered([homeVoice()]);
        },
      );
      await t.pumpWidget(ReaderApplication(api));
      await t.pumpAndSettle();
      await click(t, 'Continue reading');
      expect(asks, d.couch ? 0 : 1);
      if (!d.couch) await click(t, 'Reading mode');
      expect(button('Talk'), d.couch ? findsNothing : findsOneWidget);
      if (d.couch) {
        await t.pumpWidget(const SizedBox.shrink());
        return;
      }
      final audio = Device();
      final wire = Socket();
      final talk = Conversation(() async => wire, audio, homeVoice());
      await talk.start(at);
      wire.emit('connected');
      await t.pump();
      final end = showPanel<void>(
        t.element(button('Talk')),
        TalkPanel(talk, 'The Lantern · Chapter 1'),
      );
      await t.pumpAndSettle();
      expect(button('Speak'), findsOneWidget);
      expect(audio.capture, isNull);
      expect(find.textContaining('Home voice ·'), findsOneWidget);
      expect(find.textContaining('go to voice.home:8000'), findsOneWidget);
      final field = find.byType(TextField).last;
      await t.ensureVisible(field);
      await t.enterText(field, 'What happened?');
      t.view.viewInsets = FakeViewPadding(bottom: d.short ? 216 : 300);
      await t.pumpAndSettle();
      expect(find.text('What happened?'), findsOneWidget);
      await t.ensureVisible(find.text('Send'));
      await t.tap(find.text('Send'));
      t.view.resetViewInsets();
      await t.pumpAndSettle();
      expect(talk.lines.single.text, 'What happened?');
      wire.emit('answer', text: 'An answer. ' * 100, done: true);
      await t.pumpAndSettle();
      await t.ensureVisible(button('Speak'));
      await t.tap(button('Speak'));
      await t.pump(const Duration(milliseconds: 240));
      expect(find.text('Microphone on'), findsOneWidget);
      t.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
      t.binding.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
      await t.pumpAndSettle();
      expect(talk.phase, TalkPhase.paused);
      t.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
      t.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
      await t.pumpAndSettle();
      expect(button('Continue'), findsOneWidget);
      await t.ensureVisible(button('End conversation'));
      await click(t, 'End conversation');
      await end;
      expect(talk.lines, isEmpty);
      expect(audio.releases, 1);
      talk.dispose();
      await t.pumpWidget(const SizedBox.shrink());
      await t.pumpAndSettle();
    });
  }
}
