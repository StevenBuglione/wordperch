import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/listening/heard_book.dart';
import 'package:wordperch_playground/reader/listening/recorded_book.dart';
import 'package:wordperch_playground/reader/voice/sound_floor.dart';
import 'package:wordperch_playground/speech/music_output.dart';

import 'support/audiobook.dart';

const second = Duration(seconds: 1);

void recorded(
  String what,
  Future<void> Function(WidgetTester t, RecordedBook book, Ear ear) check, {
  AudiobookServer? on,
}) => testWidgets(what, (t) async {
  final (book, ear) = await openRecording(on ?? AudiobookServer());
  await check(t, book, ear);
  book.dispose();
  await t.pump(const Duration(seconds: 5));
});

Future<void> play(WidgetTester t, RecordedBook book) async {
  book.toggle();
  await t.pump();
  await t.pump();
}

Json sent(AudiobookServer server) => jsonDecode(server.saves.last.body) as Json;

void main() {
  recorded('It says what the page shows before anything plays', (
    t,
    book,
    ear,
  ) async {
    final words = const ReaderStrings('en');
    expect((book.title, book.author), ('The Night Ferry', 'Mara Ellison'));
    expect(book.readBy, 'Jonah Reed');
    expect(book.chapterIn(words), 'The Pier');
    expect(
      [for (final chapter in book.chapters) chapter.name],
      ['The Pier', null, 'The Crossing'],
    );
    expect(
      [for (final chapter in book.chapters) chapter.length?.inSeconds],
      [30, 30, 40],
    );
    expect((book.about, book.year), ('A crossing by night.', 1998));
    expect(book.timeAt()?.whole, const Duration(seconds: 30));
    expect(book.leftInBook, const Duration(seconds: 100));
    expect(book.bookLength, const Duration(seconds: 100));
    expect(book.refusal, isNull);
    expect(ear.sounds, isEmpty);
  });

  recorded('Files follow one another without a pause', (t, book, ear) async {
    await play(t, book);
    expect((ear.part, ear.playing, ear.level), (0, true, 1.0));
    ear.hear(59);
    expect(book.chapterHere, 1);
    ear.signal(MusicSignal.ended);
    await t.pump();
    expect((ear.part, ear.playing), (1, true));
    expect(book.chapterHere, 2);
    ear
      ..hear(39.5)
      ..signal(MusicSignal.ended);
    await t.pump();
    expect((book.playing, book.leftInBook), (false, Duration.zero));
    await play(t, book);
    expect((ear.part, book.chapterHere, book.playing), (0, 0, true));
  });

  recorded('Skipping crosses into the other file', (t, book, ear) async {
    await play(t, book);
    ear.hear(50);
    book.skip(1);
    await t.pump();
    expect((ear.part, ear.at, ear.playing), (1, 20.0, true));
    book
      ..skip(-1)
      ..skip(-1);
    await t.pump();
    expect((ear.part, ear.at, ear.playing), (0, 50.0, true));
  });

  recorded('A late report from before a jump changes nothing', (
    t,
    book,
    ear,
  ) async {
    await play(t, book);
    ear.hear(2);
    book.jump(40);
    ear.onPlace?.call(2.5, null);
    expect(book.timeAt()?.gone, const Duration(seconds: 12));
    ear.hear(42.5);
    expect(book.timeAt()?.gone, const Duration(milliseconds: 12500));
  });

  recorded('The timeline and the chapter list move without playing', (
    t,
    book,
    ear,
  ) async {
    book.seek(.5);
    expect(book.timeAt()?.gone, const Duration(seconds: 15));
    final stretch = book.stretch, moment = book.moment;
    await book.goToChapter(2);
    expect((book.chapterHere, ear.sounds.length), (2, 0));
    expect(book.stretch, isNot(stretch));
    expect(book.moment, isNot(moment));
    await play(t, book);
    expect(ear.part, 1);
  });

  final unmeasured = AudiobookServer()
    ..parts = [file(1000, null), file(2000, 40000)]
    ..chapters = [chapter(0, 0), chapter(1, 0)];
  recorded('A length the server lacks comes from the player', (
    t,
    book,
    ear,
  ) async {
    expect((book.timeAt(), book.leftInBook), (null, null));
    expect((book.bookLength, book.chapters.first.length), (null, null));
    final before = book.stretch;
    await play(t, book);
    ear.hear(1, length: 50);
    expect(book.timeAt()?.whole, const Duration(seconds: 50));
    expect(book.leftInBook, const Duration(seconds: 89));
    expect(book.stretch, isNot(before));
  }, on: unmeasured);

  recorded('Speeds go up to three times and are kept', (t, book, ear) async {
    expect(book.rates.last, 3);
    book
      ..chooseRate(2.5)
      ..chooseRate(1.1);
    expect(book.rate, 2.5);
    await play(t, book);
    expect(ear.log, contains('rate 2.5'));
    expect(book.look.recordedRate, 2.5);
    expect(book.look.rate, isNull);
  });

  recorded('The end of the chapter is where the timer stops', (
    t,
    book,
    ear,
  ) async {
    await play(t, book);
    book
      ..chooseRate(2)
      ..setTimer(-1);
    ear.hear(29);
    expect(book.playing, isTrue);
    await t.pump(const Duration(milliseconds: 499));
    expect(book.playing, isTrue);
    await t.pump(const Duration(milliseconds: 2));
    expect((book.playing, ear.playing, book.sleep), (false, false, 0));
    expect((book.chapterHere, ear.at), (1, 30.0));
  });

  recorded('A file’s end also ends its last chapter', (t, book, ear) async {
    await play(t, book);
    ear.hear(50);
    book.setTimer(-1);
    ear.signal(MusicSignal.ended);
    await t.pump();
    expect((book.playing, book.chapterHere), (false, 2));
    await play(t, book);
    expect((ear.part, ear.playing), (1, true));
  });

  recorded('A timer in minutes pauses', (t, book, ear) async {
    await play(t, book);
    book.setTimer(15);
    await t.pump(const Duration(minutes: 15));
    expect((book.playing, book.sleep), (false, 0));
  });

  recorded('Silence is shown as preparing until sound comes', (
    t,
    book,
    ear,
  ) async {
    await play(t, book);
    expect(book.preparing, isFalse);
    await t.pump(RecordedBook.slow);
    expect(book.preparing, isTrue);
    ear.hear(.5);
    expect(book.preparing, isFalse);
    book.pause();
    await t.pump(RecordedBook.slow);
    expect(book.preparing, isFalse);
  });

  recorded('A call pauses it and gives it back, a pulled plug doesn’t', (
    t,
    book,
    ear,
  ) async {
    await play(t, book);
    ear.signal(MusicSignal.interrupted);
    expect(book.playing, isFalse);
    ear.signal(MusicSignal.resumed);
    expect(book.playing, isTrue);
    ear.signal(MusicSignal.unplugged);
    expect(book.playing, isFalse);
    ear.signal(MusicSignal.resumed);
    expect(book.playing, isFalse);
  });

  recorded('A second voice takes the floor', (t, book, ear) async {
    await play(t, book);
    final other = _Other();
    expect(SoundFloor.shared.take(other), book);
    expect((book.playing, book.canCarryOn), (false, true));
    SoundFloor.shared.leave(other);
  });

  final locked = AudiobookServer()
    ..state = 'protected'
    ..parts = []
    ..chapters = [];
  recorded('A protected book says so and never plays', (t, book, ear) async {
    expect(book.refusal, HeardRefusal.protected);
    await play(t, book);
    expect((book.playing, ear.sounds.length), (false, 0));
    expect(book.timers, isNot(contains(-1)));
    expect(await book.save(), isTrue);
    expect(locked.saves, isEmpty);
  }, on: locked);

  recorded('A file that won’t play says so, and play tries again', (
    t,
    book,
    ear,
  ) async {
    ear.loads = false;
    await play(t, book);
    await t.pump();
    expect(book.playing, isFalse);
    expect(book.error, contains('won’t play here'));
    expect(ear.sounds.length, 2, reason: 'it is tried twice, not for ever');
    ear.loads = true;
    await play(t, book);
    expect((book.playing, book.error), (true, null));
    ear
      ..loads = false
      ..signal(MusicSignal.failed);
    await t.pump();
    await t.pump();
    await t.pump();
    expect(book.playing, isFalse);
    expect(book.error, contains('won’t play here'));
  });

  for (final web in [false, true]) {
    final server = AudiobookServer();
    recorded('A file that was just updated plays by itself once it is read, '
        '${web ? 'on the web' : 'in the app'}', (t, book, ear) async {
      await play(t, book);
      ear.hear(12);
      server.renews = true;
      ear.loads = !web;
      ear.signal(MusicSignal.failed);
      await t.pump();
      await t.pump();
      expect((book.renewing, book.playing, book.error), (true, true, null));
      await t.pump(RecordedBook.lookAgain * 3);
      expect((book.renewing, book.error), (true, null));
      server
        ..renews = false
        ..version = 'v2'
        ..title = 'The Night Ferry, again';
      ear.loads = true;
      await t.pump(RecordedBook.lookAgain);
      await t.pump();
      expect((book.renewing, book.playing, book.error), (false, true, null));
      expect((book.title, ear.at), ('The Night Ferry, again', 12.0));
    }, on: server);
  }

  for (final (what, version) in [('same', 'v1'), ('new', 'v2')]) {
    final quick = AudiobookServer();
    recorded('A changed file that is read at once plays, $what version', (
      t,
      book,
      ear,
    ) async {
      await play(t, book);
      ear.hear(12);
      quick.version = version;
      final before = ear.sounds.length;
      ear.signal(MusicSignal.failed);
      await t.pump();
      await t.pump();
      await t.pump();
      expect(ear.sounds.length, before + 1);
      expect((book.playing, book.error, ear.at), (true, null, 12.0));
      ear.signal(MusicSignal.failed);
      for (var i = 0; i < 6; i++) {
        await t.pump();
      }
      expect(ear.sounds.length, before + (version == 'v1' ? 1 : 2));
    }, on: quick);
  }

  final touched = AudiobookServer();
  recorded('An update that changes nothing goes on as well', (
    t,
    book,
    ear,
  ) async {
    touched.renews = true;
    ear.loads = false;
    await play(t, book);
    expect(book.renewing, isTrue);
    touched.renews = false;
    ear.loads = true;
    await t.pump(RecordedBook.lookAgain);
    await t.pump();
    expect((book.renewing, book.playing, book.error), (false, true, null));
  }, on: touched);

  final paused = AudiobookServer();
  recorded('Pausing while an update is read leaves it paused', (
    t,
    book,
    ear,
  ) async {
    paused.renews = true;
    ear.loads = false;
    await play(t, book);
    book.pause();
    expect(book.renewing, isFalse);
    paused.renews = false;
    ear.loads = true;
    await t.pump(RecordedBook.patience);
    expect((book.playing, book.error), (false, null));
    await play(t, book);
    expect((book.playing, book.error), (true, null));
  }, on: paused);

  final slow = AudiobookServer()..renews = true;
  recorded('An update that takes too long says when to come back', (
    t,
    book,
    ear,
  ) async {
    ear.loads = false;
    await play(t, book);
    await t.pump(RecordedBook.patience);
    for (var i = 0; i < 100 && book.renewing; i++) {
      await t.pump(RecordedBook.lookAgain);
    }
    expect((book.renewing, book.playing), (false, false));
    expect(book.error, contains('just updated'));
  }, on: slow);

  final gone = AudiobookServer();
  recorded('A lost connection is named as one', (t, book, ear) async {
    await play(t, book);
    ear.hear(5);
    gone.away = true;
    ear.signal(MusicSignal.failed);
    await t.pump();
    await t.pump();
    expect(book.error, contains('reach your server'));
    gone.away = false;
    await play(t, book);
    expect((ear.at, book.playing), (5.0, true));
  }, on: gone);

  testWidgets('Android shows it outside the app at the chosen speed', (
    t,
  ) async {
    final (book, ear) = await openRecording(AudiobookServer());
    book.showOutside(() => throw StateError('only on iPhone'), (
      chapter: () => book.chapterIn(const ReaderStrings('en')),
      play: 'Play',
      pause: 'Pause',
      back: 'Back 15 seconds',
      ahead: 'Forward 30 seconds',
      heading: 'Listening',
    ));
    await t.pump();
    expect(ear.shown, isNull);
    book.chooseRate(2);
    await play(t, book);
    ear.hear(10);
    expect(
      (ear.shown?.title, ear.shown?.seconds, ear.shown?.length),
      ('The Pier', 5.0, 15.0),
    );
    expect(ear.shown?.artist, 'The Night Ferry');
    expect(ear.shown?.back, 'Back 15 seconds');
    ear.signal(MusicSignal.back);
    expect(ear.shown?.seconds, 0);
    ear.onSeek!(14);
    expect(ear.shown?.seconds, closeTo(14, .01));
    ear.signal(MusicSignal.ahead);
    expect(book.chapterHere, 1);
    book.pause();
    expect(ear.shown?.playing, isFalse);
    book.dispose();
    expect(ear.disposed, isTrue);
    await t.pump(second);
  });

  testWidgets('Closing keeps the place', (t) async {
    final server = AudiobookServer();
    final (book, ear) = await openRecording(server);
    await play(t, book);
    ear.hear(12);
    book.dispose();
    await t.pump();
    expect(sent(server), {
      'version': 'v1',
      'part': 0,
      'atMs': 12000,
      'device': 'Kitchen phone',
    });
    expect(server.saves.last.headers['WordPerch-Reader'], 'alice');
  });

  recorded('Hearing it to the end finishes it, playing on begins anew', (
    t,
    book,
    ear,
  ) async {
    final told = <bool>[];
    book.finished = told.add;
    await play(t, book);
    await book.goToChapter(2);
    await t.pump();
    await t.pump();
    expect(told, isEmpty);
    ear.signal(MusicSignal.ended);
    expect(told, [true]);
    await play(t, book);
    expect(told, [true, false]);
    expect(book.here, (part: 0, at: 0));

    ear.signal(MusicSignal.ended);
    ear.signal(MusicSignal.ended);
    await book.goToChapter(1);
    await play(t, book);
    expect(told.where((over) => !over), hasLength(1));
  });

  recorded('Only a recording that ran to its end goes on', (
    t,
    book,
    ear,
  ) async {
    final after = <HeardRest?>[];
    book.afterwards = after.add;
    await play(t, book);
    await book.goToChapter(2);
    await t.pump();
    await t.pump();
    book.setTimer(-1);
    ear.hear(39.9);
    await t.pump(second);
    expect(book.playing, isFalse);
    expect(after, isEmpty);

    await play(t, book);
    await book.goToChapter(2);
    await t.pump();
    await t.pump();
    book.setTimer(30);
    ear.signal(MusicSignal.ended);
    expect(book.playing, isFalse);
    expect(after.single?.choice, 30);
    expect(book.sleep, 0);
  });

  recorded('A timer goes over to the next recording', (t, book, ear) async {
    await play(t, book);
    book.restLike((
      choice: 30,
      at: DateTime.now().add(const Duration(minutes: 2)),
    ));
    expect(book.sleep, 30);
    await t.pump(const Duration(minutes: 1));
    expect(book.playing, isTrue);
    await t.pump(const Duration(minutes: 1));
    expect((book.playing, book.sleep), (false, 0));
  });
}

class _Other implements Speaks {
  @override
  bool get sounding => true;
  @override
  bool get canCarryOn => false;
  @override
  void giveWay() {}
  @override
  void carryOn() {}
}
