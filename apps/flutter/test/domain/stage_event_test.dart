import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/stage_event.dart';

StageEvent at(int place, {int answer = 1, String surface = 'a', int? sound}) =>
    StageEvent(
      answer: answer,
      at: place,
      surface: surface,
      plain: '$surface$place',
      sound: sound,
      messages: const [
        {'version': '1.0', 'createSurface': <String, Object?>{}},
      ],
    );

StagePoint heard(
  int place, {
  int answer = 1,
  int sound = 1 << 30,
  bool finished = false,
}) => (answer: answer, at: place, sound: sound, finished: finished);

List<String> names(List<StageEvent> events) => [
  for (final event in events) event.plain,
];

void main() {
  test('events wait for their word and keep their order', () {
    final reel = StageReel()
      ..add(at(40))
      ..add(at(10))
      ..add(at(10, surface: 'b'));
    expect(names(reel.hear(heard(5))), isEmpty);
    expect(names(reel.hear(heard(12))), ['a10', 'b10']);
    expect(names(reel.hear(heard(60))), ['a40']);
    expect(reel.isEmpty, isTrue);
  });

  test('sound holds back an estimate that runs early', () {
    final reel = StageReel()..add(at(10, sound: 900));
    expect(reel.hear(heard(30, sound: 400)), isEmpty);
    expect(names(reel.hear(heard(30, sound: 900))), ['a10']);
  });

  test('a place past the end is due when the answer ends', () {
    final reel = StageReel()..add(at(9000));
    expect(reel.hear(heard(100)), isEmpty);
    expect(names(reel.hear(heard(100, finished: true))), ['a9000']);
  });

  test('an interruption drops what was not heard', () {
    final reel = StageReel()
      ..add(at(10))
      ..add(at(50));
    expect(names(reel.hear(heard(20))), ['a10']);
    reel.cut(1);
    expect(reel.hear(heard(80, finished: true)), isEmpty);
  });

  test('a late picture gives way to a later one, but its changes land', () {
    final reel = StageReel()..add(at(50, surface: 'b'));
    expect(names(reel.hear(heard(60))), ['b50']);
    reel
      ..add(at(20))
      ..add(at(30, surface: 'b'));
    expect(names(reel.hear(heard(61))), ['b30']);
  });

  test('nothing from an older answer lands in a newer one', () {
    final reel = StageReel()..add(at(10));
    expect(names(reel.hear(heard(0, answer: 2))), isEmpty);
    reel.add(at(0));
    expect(names(reel.hear(heard(5, answer: 2))), isEmpty);
  });

  test('progress passes even when a picture is already up', () {
    final reel = StageReel()..add(at(30));
    expect(reel.hear(heard(40)), hasLength(1));
    reel.add(
      StageEvent.fromJson(const {
        'answer': 1,
        'at': 0,
        'surface': '',
        'looking': {'chapter': 6},
      }),
    );
    final due = reel.hear(heard(40)).single;
    expect((due.searching, due.looking), (true, 6));
  });

  test('an event is read from the wire', () {
    final event = StageEvent.fromJson(const {
      'answer': 3,
      'at': 42,
      'sound': 2600,
      'surface': 'edge',
      'source': 'quoted',
      'plain': 'Wren.',
      'chapter': 5,
      'quote': 'She left.',
      'from': 'wren',
      'place': {'href': 'c5', 'start': 1180, 'end': 1190},
      'messages': [
        {'version': '1.0'},
      ],
    });
    expect(event.source, StageSource.quoted);
    expect(event.place, (href: 'c5', start: 1180, end: 1190));
    expect((event.sound, event.from, event.chapter), (2600, 'wren', 5));
    expect(event.searching, isFalse);
  });

  test('a kept picture reads back as it was shown', () {
    const shown = StageEvent(
      answer: 4,
      at: 90,
      surface: 'ties',
      plain: 'Tomas works for Ruth.',
      source: StageSource.whatIf,
      chapter: 4,
      quote: 'Ruth paid him.',
      messages: [
        {'version': '1.0'},
      ],
    );
    final kept = shown.toKept(by: 'ChatGPT');
    final back = StageEvent.fromJson(kept);
    expect(kept['by'], 'ChatGPT');
    expect(back.surface, 'ties');
    expect(back.plain, shown.plain);
    expect(back.source, StageSource.whatIf);
    expect((back.chapter, back.quote), (4, 'Ruth paid him.'));
    expect(back.messages, shown.messages);
  });
}
