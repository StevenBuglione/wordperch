import 'dart:async';

import 'package:flutter/widgets.dart';

import '../../data/audiobooks.dart';
import '../../data/catalog.dart';
import '../components.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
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
}) async {
  final copy = book.recording, door = session.playRecording;
  final look = StyleScope.of(context)?.settings;
  if (copy == null || door == null || look == null) return;
  final words = context.words;
  final playing = heardNow(session, book);
  if (playing != null) {
    door(playing);
    return _begin(playing, chapter);
  }
  final RecordedBook opened;
  try {
    opened = await RecordedBook.open(
      AudiobookShelf(session.api, session.reader.id),
      copy.id,
      look,
    );
  } on Object catch (error) {
    if (context.mounted) toast(context, humanError(error));
    return;
  }
  if (!context.mounted) return opened.dispose();
  opened.showOutside(
    () => NowPlaying(
      opened,
      () => opened.chapterIn(words) ?? opened.title,
      () => opened.cover(_artwork),
    ),
    (
      next: words.musicNext,
      play: words.musicPlay,
      pause: words.musicPause,
      heading: words.musicTitle,
    ),
  );
  door(opened);
  await _begin(opened, chapter);
}

const _artwork = 600;

Future<void> _begin(HeardBook book, int? chapter) async {
  if (book.refusal != null) return;
  if (chapter != null) await book.goToChapter(chapter);
  if (!book.playing) book.toggle();
}
