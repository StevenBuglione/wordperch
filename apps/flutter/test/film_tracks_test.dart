import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart';
import 'package:wordperch_playground/data/remote.dart';
import 'package:wordperch_playground/data/tv_film_player.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/watch/track_names.dart';

import 'support/films.dart';

void main() {
  test('a track is called by its language and what it is for', () {
    final names = trackNames(const ReaderStrings('en'), [
      track('0', null, 'eng'),
      track('1', null, 'en'),
      track('2', null, 'en', forced: true),
      track('3', null, 'en', sounds: true),
      track('4', 'Director', 'pt-BR'),
      track('5', 'Dansk', 'da'),
      track('6', null, 'eu'),
      track('7', null, 'und'),
      track('8', 'French, for all', 'fre'),
    ]);
    expect(names, [
      'English',
      'English 2',
      'English · Only other languages',
      'English · With sounds',
      'Portuguese (Brazil) · Director',
      'Danish · Dansk',
      'EU',
      'Track 8',
      'French, for all',
    ]);
  });

  test('a phone hears what a track on the TV is for', () {
    const film = RemoteFilmNow({
      'work': 'lamp',
      'title': 'The Lamp Room',
      'subtitles': [
        {'id': '0', 'language': 'en', 'forced': true},
        {'id': '1', 'language': 'en', 'sounds': true},
      ],
    });
    expect(film.subtitles, [
      track('0', null, 'en', forced: true),
      track('1', null, 'en', sounds: true),
    ]);
  });

  testWidgets('the TV gets the files beside a film with its address', (
    t,
  ) async {
    const channel = MethodChannel('wordperch/watch');
    final calls = <MethodCall>[];
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, (
      call,
    ) async {
      calls.add(call);
      return null;
    });
    addTearDown(
      () => t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        channel,
        null,
      ),
    );
    const file = VideoSubtitleFile(
      id: 'file-0',
      address: 'api/v2/play/main/subtitles/file-0?ticket=t',
      language: 'en',
      forced: true,
    );
    final player = TvFilmPlayer();
    await player.open(
      Uri.parse('https://server.example/film'),
      start: const Duration(seconds: 3),
      beside: [
        (
          id: file.id,
          address: Uri.parse('https://server.example/').resolve(file.address),
          name: file.name_,
          language: file.language,
          forced: file.forced ?? false,
          sounds: file.sounds ?? false,
        ),
      ],
    );
    final asked = (calls.single.arguments as Map)['value'] as Map;
    expect(asked['start'], 3000);
    expect(asked['subtitles'], [
      {
        'id': 'file-0',
        'address':
            'https://server.example/api/v2/play/main/subtitles/file-0?ticket=t',
        'name': null,
        'language': 'en',
        'forced': true,
        'sounds': false,
      },
    ]);
    player.dispose();
  });

  testWidgets('the TV says when it can’t play the sound', (t) async {
    const channel = MethodChannel('wordperch/watch');
    final messenger = t.binding.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(channel, (_) async => null);
    addTearDown(() => messenger.setMockMethodCallHandler(channel, null));
    final player = TvFilmPlayer();
    final film = Uri.parse('https://server.example/film');
    await player.open(film, start: Duration.zero);
    await messenger.handlePlatformMessage(
      channel.name,
      channel.codec.encodeMethodCall(
        const MethodCall('state', {
          'turn': 1,
          'state': 'paused',
          'silent': true,
        }),
      ),
      (_) {},
    );
    expect(player.silent, isTrue);
    await player.open(film, start: Duration.zero);
    expect(player.silent, isFalse);
    player.dispose();
  });
}
