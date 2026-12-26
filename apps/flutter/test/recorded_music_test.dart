import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/domain/music.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/listening/recorded_book.dart';
import 'package:wordperch_playground/reader/music/reading_music.dart';
import 'package:wordperch_playground/speech/music_output.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'support/audiobook.dart';
import 'support/music.dart';

const _words = (next: 'Next', play: 'Play', pause: 'Pause', heading: 'Music');
final _outside = (
  chapter: () => null as String?,
  play: 'Play',
  pause: 'Pause',
  back: 'Back',
  ahead: 'On',
  heading: 'Music',
);

class _Rig {
  _Rig(this.t, this.replies, this.session, this.book, this.ear, this.music);
  final WidgetTester t;
  final RecordedMusic replies;
  final LibrarySession session;
  final RecordedBook book;
  final Ear ear;
  final ReadingMusic music;
  static final outputs = <FakeOutput>[];
  FakeOutput get under => outputs.last;

  static Future<_Rig> open(
    WidgetTester t, {
    void Function(RecordedMusic replies)? before,
  }) async {
    outputs.clear();
    final replies = RecordedMusic(step: 'on');
    before?.call(replies);
    final api = StudioLibrary('standard', music: replies).open(tv: false);
    final session = LibrarySession(
      Access(api, browser: false),
      ReaderIdentity.fromJson({'id': 'u', 'name': 'A reader', 'role': 'USER'}),
    );
    session.music.makeOutput = () {
      outputs.add(FakeOutput());
      return outputs.last;
    };
    final (book, ear) = await openRecording(AudiobookServer());
    book.showOutside(() => throw StateError('no lock screen'), _outside);
    final music = ReadingMusic(session, book, book.id, words: _words);
    final rig = _Rig(t, replies, session, book, ear, music);
    addTearDown(() {
      rig.leave();
      session.dispose();
      api.close();
    });
    await rig.settle();
    return rig;
  }

  bool _left = false;
  void leave() {
    if (_left) return;
    _left = true;
    book.dispose();
  }

  Future<void> settle() async {
    for (var i = 0; i < 40; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
  }
}

void main() {
  testWidgets('a recording asks for its own music and its own chapters', (
    t,
  ) async {
    final rig = await _Rig.open(t);
    expect(
      rig.replies.asked.where((line) => line.contains('books/')),
      everyElement(contains('books/night-ferry/music')),
    );
    expect(rig.book.music, rig.music);
    expect(
      [for (final one in rig.music.choices.chapters) one.href],
      ['heard:0', 'heard:1', 'heard:2'],
    );
    expect(rig.music.choices.chapters.first.title, 'The Pier');
  });

  testWidgets('music goes quiet under the voice and comes back up', (t) async {
    final rig = await _Rig.open(t);
    expect(rig.music.on, isTrue);
    expect(rig.under.playing, isTrue);
    final alone = rig.under.level;
    expect(alone, loudness(usualVolume, speaking: false));
    rig.book.toggle();
    await rig.settle();
    expect(rig.ear.playing, isTrue);
    expect(rig.under.playing, isTrue);
    expect(rig.under.level, loudness(usualVolume, speaking: true));
    rig.book.pause();
    await rig.settle();
    expect(rig.under.level, alone);
  });

  testWidgets('one notification answers for the voice and the music', (
    t,
  ) async {
    final rig = await _Rig.open(t);
    expect(rig.under.shown, isNotNull);
    rig.book.toggle();
    await rig.settle();
    expect(rig.ear.shown?.title, 'The Night Ferry');
    expect(rig.under.shown, isNull);
    void both(MusicSignal signal) {
      rig.ear.signal(signal);
      rig.under.signal(signal);
    }

    both(MusicSignal.pause);
    await rig.settle();
    expect((rig.ear.playing, rig.under.playing), (false, false));
    expect(rig.session.music.quieted, isEmpty);
    both(MusicSignal.play);
    await rig.settle();
    expect((rig.ear.playing, rig.under.playing), (true, true));
    rig.music.pause();
    await rig.settle();
    both(MusicSignal.pause);
    both(MusicSignal.play);
    await rig.settle();
    expect((rig.ear.playing, rig.under.playing), (true, false));
  });

  testWidgets('a call quiets both and both go on after it', (t) async {
    final rig = await _Rig.open(t);
    rig.book.toggle();
    await rig.settle();
    for (final signal in [MusicSignal.interrupted, MusicSignal.resumed]) {
      rig.ear.signal(signal);
      rig.under.signal(signal);
      await rig.settle();
      final plays = signal == MusicSignal.resumed;
      expect((rig.ear.playing, rig.under.playing), (plays, plays));
    }
  });

  testWidgets('closing a recording ends its music', (t) async {
    final rig = await _Rig.open(t);
    rig.book.toggle();
    await rig.settle();
    expect(rig.under.disposed, isFalse);
    rig.leave();
    await rig.settle();
    expect((rig.ear.disposed, rig.under.disposed), (true, true));
  });
}
