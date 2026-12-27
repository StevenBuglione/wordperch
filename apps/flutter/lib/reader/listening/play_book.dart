import 'dart:async';

import 'package:flutter/widgets.dart';

import '../../data/api.dart' show ApiFailure;
import '../../data/catalog.dart';
import '../../data/next_to_hear.dart';
import '../../data/reading_settings.dart';
import '../components.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../lock/scope.dart';
import '../music/reading_music.dart';
import '../now_playing.dart';
import 'heard_book.dart';
import 'recorded_book.dart';

HeardBook? heardNow(LibrarySession session, CatalogBook book) =>
    switch (session.heard.value) {
      final now? when now.id == book.recording?.id => now,
      _ => null,
    };

Future<void> playBook(
  BuildContext context,
  LibrarySession session,
  CatalogBook book, {
  int? chapter,
  bool again = false,
  bool plays = true,
}) async {
  final door = session.playRecording;
  final look = StyleScope.of(context)?.settings;
  if (book.recording == null || door == null || look == null) return;
  final display = displayOf(context);
  final desk = _Desk(
    session,
    look,
    context.words,
    accompanied: (display.mobile || display.couch) && !session.offline,
    screenReader: MediaQuery.accessibleNavigationOf(context),
    unlocked: AppLockScope.of(context)?.whenOpen,
  );
  final playing = heardNow(session, book);
  if (playing != null) {
    door(playing);
    if (plays) await _begin(playing, chapter, again: again);
    return;
  }
  final RecordedBook opened;
  try {
    opened = await desk.open(book);
  } on Object catch (error) {
    if (context.mounted) toast(context, humanError(error));
    return;
  }
  if (!context.mounted) return opened.dispose();
  desk.furnish(opened);
  if (!door(opened)) return opened.dispose();
  if (plays) await _begin(opened, chapter, again: again);
}

class _Desk {
  _Desk(
    this.session,
    this.look,
    this.words, {
    required this.accompanied,
    required this.screenReader,
    required this.unlocked,
  });
  final LibrarySession session;
  final ReadingSettings look;
  final ReaderStrings words;
  final bool accompanied, screenReader;
  final Future<void> Function()? unlocked;

  Future<RecordedBook> open(CatalogBook book) => RecordedBook.open(
    session.recordings,
    book.recording!.id,
    look,
    shelved: book,
  );

  void furnish(RecordedBook opened) {
    opened
      ..showOutside(
        () => NowPlaying(
          opened,
          () => opened.chapterIn(words) ?? opened.title,
          () => opened.cover(_artwork),
        ),
        (
          chapter: () => opened.chapterIn(words),
          play: words.readerChromePlay,
          pause: words.readerPlaybackPause,
          back: words.remoteBackSeconds,
          ahead: words.listenAheadSeconds,
          heading: words.musicTitle,
        ),
      )
      ..finished = ((over) => unawaited(_mark(opened, over)))
      ..afterwards = (rest) => unawaited(_goOn(opened, rest));
    if (!accompanied) return;
    ReadingMusic(
      session,
      opened,
      opened.id,
      words: (
        next: words.musicNext,
        play: words.musicPlay,
        pause: words.musicPause,
        heading: words.musicTitle,
      ),
      screenReader: screenReader,
      unlocked: unlocked,
    );
  }

  Future<void> _mark(RecordedBook opened, bool over) async {
    final book = opened.shelved;
    if (book == null) return;
    try {
      if (await session.finish(book.id, over: over)) session.refresh();
    } on Object catch (_) {}
  }

  Future<void> _goOn(RecordedBook ended, HeardRest? rest) async {
    bool stays() => session.heard.value == ended && !ended.playing;
    final book = ended.shelved;
    if (book == null || session.offline) return;
    try {
      final next = await nextToHear(session.api, book.id);
      if (next == null || !stays()) return;
      final opened = await open(next);
      if (opened.refusal != null || !stays()) return opened.dispose();
      furnish(opened);
      if (!(session.followRecording?.call(ended, opened) ?? false)) {
        return opened.dispose();
      }
      opened
        ..restLike(rest)
        ..toggle();
    } on ApiFailure catch (_) {}
  }
}

const _artwork = 600;

Future<void> _begin(HeardBook book, int? chapter, {required bool again}) async {
  if (book.refusal != null) return;
  if (again) await book.startAgain();
  if (chapter != null) await book.goToChapter(chapter);
  if (!book.playing) book.toggle();
}
