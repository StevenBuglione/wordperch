import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/plays_here.dart';
import 'package:wordperch_playground/speech/format_check.dart';
import 'package:wordperch_playground/speech/music_output.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  final asked = <String>[], opened = <String>[];
  KnowsSound knowing(Map<String, bool?> answers) => (type) async {
    asked.add(type);
    return answers[formatOf(type) ?? (type.contains('ogg') ? 'ogg' : 'm4a')];
  };
  OpensSound opening(Set<String> known) => (sound) async {
    final found = await sound.open();
    expect((await sound.read(0, found.length)).length, found.length);
    opened.add(found.type);
    return known.contains(switch (found.type) {
      'audio/mp4' => 'm4a',
      'audio/ogg; codecs=opus' => 'opus',
      _ => 'ogg',
    });
  };
  void use(FormatCheck check) => whenFormatNeeded = check.ask;

  setUp(() {
    asked.clear();
    opened.clear();
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
  });
  tearDown(() {
    debugDefaultTargetPlatformOverride = null;
    whenFormatNeeded = null;
    unheardFormats.value = const {};
  });

  test('nothing is asked before a recording in a doubted format', () async {
    use(FormatCheck(knows: knowing({}), opens: opening({})));
    for (final format in [null, 'm4b', 'm4a', 'mp3', 'flac', 'wav']) {
      expect(playsHere(format), isTrue);
    }
    await pumpEventQueue();
    expect([...asked, ...opened], isEmpty);
  });

  test('each format is asked once, when the first one needs it', () async {
    use(FormatCheck(knows: knowing({'ogg': false, 'opus': true})));
    expect(playsHere('ogg'), isTrue, reason: 'nobody waits for the answer');
    playsHere('ogg');
    await pumpEventQueue();
    expect(asked, ['audio/ogg; codecs=vorbis']);
    expect(playsHere('ogg'), isFalse);
    playsHere('opus');
    await pumpEventQueue();
    expect(asked, hasLength(2));
    expect(unheardFormats.value, {'ogg'});
  });

  test('a system that answers has nothing opened', () async {
    final check = FormatCheck(
      knows: knowing({'ogg': false, 'opus': true}),
      opens: opening({}),
    );
    await check.learn('ogg');
    await check.learn('opus');
    expect(opened, isEmpty);
    expect(unheardFormats.value, {'ogg'});
  });

  test('a browser that says maybe opens a silent file', () async {
    final check = FormatCheck(
      knows: knowing({}),
      opens: opening({'m4a', 'opus'}),
    );
    await check.learn('ogg');
    await check.learn('opus');
    expect(unheardFormats.value, {'ogg'});
    expect(opened, [
      'audio/mp4',
      'audio/ogg; codecs=vorbis',
      'audio/mp4',
      'audio/ogg; codecs=opus',
    ]);
  });

  test('a browser that opens nothing at all proves nothing', () async {
    await FormatCheck(knows: knowing({}), opens: opening({})).learn('ogg');
    expect(unheardFormats.value, isEmpty);
    expect(opened, ['audio/mp4']);
  });

  test('a browser without any decoder is not given a file', () async {
    final check = FormatCheck(
      knows: knowing({'m4a': false}),
      opens: opening({}),
    );
    await check.learn('ogg');
    expect(opened, isEmpty);
    expect(unheardFormats.value, isEmpty);
  });

  test('a check that breaks proves nothing', () async {
    await FormatCheck(
      knows: (_) async => throw StateError('no player'),
    ).learn('ogg');
    expect(unheardFormats.value, isEmpty);
  });

  testWidgets('no answer within two seconds means unknown', (tester) async {
    final never = Completer<bool>();
    var done = false;
    final check = FormatCheck(
      knows: (_) async => null,
      opens: (_) => never.future,
    );
    unawaited(check.learn('ogg').then((_) => done = true));
    await tester.pump(const Duration(milliseconds: 1900));
    expect(done, isFalse);
    await tester.pump(const Duration(milliseconds: 200));
    expect(done, isTrue);
    never.complete(false);
    await tester.pump();
    expect(playsHere('ogg'), isTrue);
    debugDefaultTargetPlatformOverride = null;
  });

  test('Android plays them all and is not asked', () async {
    debugDefaultTargetPlatformOverride = TargetPlatform.android;
    use(FormatCheck(knows: knowing({}), opens: opening({})));
    playsHere('ogg');
    await pumpEventQueue();
    expect([...asked, ...opened], isEmpty);
  });
}
