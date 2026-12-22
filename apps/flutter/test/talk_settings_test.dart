import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/settings/phone_switch.dart';
import 'package:wordperch_playground/reader/voice/talk.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/studio/voice.dart';

import 'library_test.dart' show click;
import 'reader_language_test.dart' show stored;
import 'reader_settings_test.dart' show back, tap;
import 'reader_voice_test.dart' show Device, w;
import 'review_test.dart' show button;
import 'voice_picker_test.dart' show beat;

void main() {
  Future<Device> open(WidgetTester t, StudioLibrary library) async {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = Size(Display.phone.w, Display.phone.h);
    addTearDown(t.view.reset);
    final audio = Device();
    final Api api = library.open(tv: false);
    addTearDown(api.close);
    await t.pumpWidget(
      VoiceScope(
        sampleConversation,
        audio: () => audio,
        child: ReaderApplication(api, style: await stored({'welcomed': '1'})),
      ),
    );
    await t.pumpAndSettle();
    await click(t, 'Account');
    await tap(t, 'Settings');
    await tap(t, w.settingsSectionVoiceAsk);
    return audio;
  }

  Future<void> press(WidgetTester t, String words) async {
    final target = find.text(words).last;
    await t.ensureVisible(target);
    await t.pumpAndSettle();
    await t.tap(target);
    await t.pumpAndSettle();
  }

  Future<void> close(WidgetTester t) async {
    await t.pumpWidget(const SizedBox.shrink());
    await t.pump(const Duration(seconds: 1));
  }

  testWidgets('a voice is heard, set and still set when it is opened again', (
    t,
  ) async {
    final audio = await open(t, StudioLibrary('missing'));
    expect(find.text(w.voiceOwn), findsOneWidget);
    await press(t, w.talkVoice);
    await t.tap(find.byTooltip(w.voicePickNext));
    await t.pumpAndSettle();
    await t.tap(button(w.voicePickHear('Alto')));
    await beat(t);
    expect(audio.samples, hasLength(1));
    audio.drains.last();
    await press(t, w.voicePickUse('Alto'));
    expect(find.text(w.voicePickInUse), findsOneWidget);
    await back(t);
    expect(audio.releases, 1);
    expect(find.text('Alto'), findsOneWidget);
    await press(t, w.talkVoice);
    expect(find.text(w.voicePickAt('2', '3')), findsOneWidget);
    expect(find.text(w.voicePickInUse), findsOneWidget);
    await close(t);
  });

  testWidgets('another provider’s agent is agreed to and then used', (t) async {
    final audio = await open(t, StudioLibrary('missing'));
    await press(t, w.talkAgent);
    for (final provider in [w.talkThisServer, 'ChatGPT', 'Harbor']) {
      expect(find.text(provider), findsOneWidget);
    }
    expect(find.text(w.talkNeedsAccount('ChatGPT')), findsOneWidget);
    await press(t, 'Harbor Swift');
    expect(find.text(w.voicePickFirst('Harbor Swift')), findsOneWidget);
    expect(button(w.voicePickHear(w.voiceOwn)), findsNothing);
    await t.tap(find.byTooltip(w.voicePickNext));
    await t.pumpAndSettle();
    expect(audio.samples, isEmpty);
    await press(t, w.talkAllow);
    expect(find.text(w.voicePickInUse), findsOneWidget);
    expect(button(w.voicePickHear('Tide')), findsOneWidget);
    await back(t);
    expect(find.text('Harbor Swift'), findsOneWidget);
    expect(find.text('Tide'), findsOneWidget);
    await press(t, w.talkAgent);
    await press(t, w.voiceStopSending('talk.harbor.test'));
    await back(t);
    expect(find.text('Home voice'), findsOneWidget);
    await close(t);
  });

  testWidgets('an agent that needs an account opens its sign-in', (t) async {
    await open(t, StudioLibrary('missing'));
    await press(t, w.talkAgent);
    await t.tap(find.text('Codex'));
    await t.pump(const Duration(seconds: 1));
    await beat(t);
    await t.pump(const Duration(seconds: 1));
    final sheet = find.textContaining('WREN');
    expect(sheet, findsWidgets);
    Navigator.of(t.element(sheet.first)).pop();
    await beat(t);
    await t.pump(const Duration(seconds: 1));
    await close(t);
  });

  testWidgets('Talk turns off and on', (t) async {
    await open(t, StudioLibrary('missing'));
    final on = find.byType(PhoneSwitch).first;
    await t.tap(on);
    await t.pumpAndSettle();
    expect(find.text(w.talkOff), findsOneWidget);
    expect(find.text(w.talkAgent), findsNothing);
    await t.tap(on);
    await t.pumpAndSettle();
    expect(find.text(w.talkAgent), findsOneWidget);
    await close(t);
  });
}
