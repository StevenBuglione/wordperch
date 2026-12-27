import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/plays_here.dart';
import 'package:wordperch_playground/speech/format_check.dart';
import 'package:wordperch_playground/speech/music_output.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  final asked = <String>[];
  OpensSound opening(Set<String> known) => (MusicSound sound) async {
    final found = await sound.open();
    expect((await sound.read(0, found.length)).length, found.length);
    asked.add(found.type);
    return known.contains(formatOf(found.type) ?? 'm4a');
  };

  setUp(() {
    asked.clear();
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
  });
  tearDown(() {
    debugDefaultTargetPlatformOverride = null;
    unheardFormats.value = const {};
  });

  test('an iPhone learns which formats it cannot open', () async {
    await learnFormats(opens: opening({'m4a', 'opus'}));
    expect(unheardFormats.value, {'ogg'});
    expect(playsHere('ogg'), isFalse);
    expect(playsHere('opus'), isTrue);
    expect(playsHere(null), isTrue);
    expect(asked, hasLength(3));
  });

  test('a player that opens nothing at all proves nothing', () async {
    await learnFormats(opens: opening({}));
    expect(unheardFormats.value, isEmpty);
    expect(asked, ['audio/mp4']);
  });

  test('a check that breaks proves nothing', () async {
    await learnFormats(opens: (_) async => throw StateError('no player'));
    expect(unheardFormats.value, isEmpty);
  });

  test('Android plays them all and is not asked', () async {
    debugDefaultTargetPlatformOverride = TargetPlatform.android;
    await learnFormats(opens: opening({}));
    expect(asked, isEmpty);
  });
}
