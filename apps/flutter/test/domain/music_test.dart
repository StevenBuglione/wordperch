import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart';
import 'package:wordperch_playground/domain/music.dart';

MusicChoice album(String item, {String source = 'wordperch-music-files'}) =>
    MusicChoice(
      kind: MusicChoiceKind.album,
      source: source,
      item: item,
      title: item,
      available: true,
    );

const none = MusicChoice(kind: MusicChoiceKind.none, available: true);

MusicCapabilities able({
  bool streams = true,
  bool controls = false,
  List<String> actions = const [],
  List<String> lists = const [],
}) => MusicCapabilities(
  streams: streams,
  controls: controls,
  lists: lists,
  searches: false,
  artwork: false,
  metadata: false,
  destinations: false,
  actions: actions,
);

void main() {
  test('A chapter keeps its own music, silence included', () {
    final music = BookMusic(
      on: true,
      book: album('a'),
      chapters: [
        ChapterMusic(href: 'two', music: album('b')),
        const ChapterMusic(href: 'three', music: none),
      ],
    );
    expect(musicDue(music, 'one')!.item, 'a');
    expect(musicDue(music, 'two')!.item, 'b');
    expect(musicDue(music, 'three'), isNull);
    expect(musicDue(null, 'one'), isNull);
    expect(
      musicDue(
        BookMusic(on: false, book: music.book, chapters: music.chapters),
        'two',
      ),
      isNull,
    );
  });

  test('The same album in another chapter is the same music', () {
    expect(sameMusic(album('a'), album('a')), isTrue);
    expect(sameMusic(album('a'), album('a', source: 'other')), isFalse);
    expect(sameMusic(album('a'), none), isFalse);
    expect(sameMusic(none, null), isTrue);
  });

  test('Only a declared ability counts, and unknown names are ignored', () {
    final can = able(
      controls: true,
      actions: const ['play', 'teleport'],
      lists: const ['albums', 'moods'],
    );
    expect(does(can, MusicAction.play), isTrue);
    expect(does(can, MusicAction.next), isFalse);
    expect(does(able(actions: const ['play']), MusicAction.play), isFalse);
    expect(listed(can, MusicItemKind.album), isTrue);
    expect(listed(can, MusicItemKind.playlist), isFalse);
  });

  test('Music plays elsewhere only where the reader put it', () {
    expect(playsElsewhere(able(), placed: true), isFalse);
    expect(playsElsewhere(able(controls: true), placed: false), isFalse);
    expect(playsElsewhere(able(controls: true), placed: true), isTrue);
    expect(
      playsElsewhere(able(streams: false, controls: true), placed: false),
      isTrue,
    );
  });

  test('A voice lowers music and never raises it', () {
    for (final chosen in [0.0, .2, .5, 1.0]) {
      final alone = loudness(chosen, speaking: false);
      final under = loudness(chosen, speaking: true);
      expect(under, chosen == 0 ? 0 : lessThan(alone / 5));
    }
    expect(loudness(4, speaking: false), 1);
  });

  test('Times read as a player writes them', () {
    expect(clock(0), '0:00');
    expect(clock(341.9), '5:41');
    expect(clock(3725), '1:02:05');
  });
}
