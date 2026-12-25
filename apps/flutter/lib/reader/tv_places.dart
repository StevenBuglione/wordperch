import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/progress.dart';
import '../data/reading_journal.dart';
import '../ui/couch/button.dart';
import 'components.dart';
import 'contents/names.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

class TvPlaces with WidgetsBindingObserver {
  TvPlaces(this.reader, this.visible, this.offer, {this.followed}) {
    reader.addListener(moved);
    reader.waiting?.open.add(reader.bookId);
    WidgetsBinding.instance.addObserver(this);
    playback = Timer.periodic(const Duration(seconds: 10), (_) {
      if (reader.focus || reader.listening) unawaited(persist());
    });
    check = Timer.periodic(
      const Duration(seconds: 30),
      (_) => persist(compare: true),
    );
  }
  static const again = Duration(seconds: 5);
  final ReadingSession reader;
  final bool Function() visible;
  final Future<void> Function() offer;
  final void Function(Checkpoint place)? followed;
  late final Timer playback, check;
  Timer? turn, _retry;
  Location? last;
  bool _disposed = false, _busy = false, _wake = false;

  bool get _moving => reader.playing || reader.speaking.value;

  void moved() {
    if (_disposed) return;
    final point = (href: reader.href, offset: reader.offset);
    if (point == last) return;
    last = point;
    turn?.cancel();
    if (reader.focus || reader.listening || reader.original) return;
    turn = Timer(const Duration(milliseconds: 1500), persist);
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) unawaited(persist(compare: true));
  }

  Future<void> persist({bool compare = false}) async {
    if (_disposed) return;
    if (_busy) {
      _wake |= compare;
      return;
    }
    _busy = true;
    _retry?.cancel();
    final journal = reader.journal;
    try {
      if (compare && !journal.conflicted) {
        final there = await journal.newer();
        if (_disposed) return;
        if (there != null) await _meet(there);
      }
      if (_disposed) return;
      if (!journal.conflicted) await reader.save();
      if (_disposed) return;
      if (journal.remote case final there? when journal.conflicted) {
        await _meet(there);
      }
      if (await reader.unsent) _tryAgain();
    } on ApiFailure catch (e) {
      if (e.unavailable) _tryAgain();
    } finally {
      _busy = false;
      if (_wake && !_disposed) {
        _wake = false;
        unawaited(persist(compare: true));
      }
    }
  }

  void _tryAgain() {
    if (_disposed) return;
    _retry?.cancel();
    _retry = Timer(again, () => persist(compare: true));
  }

  Future<void> _meet(Checkpoint there) async {
    final journal = reader.journal;
    if (!reader.changed && !_moving) {
      final here = (href: reader.href, offset: reader.offset);
      if (!visible()) return;
      journal.take(there);
      if (here == (href: there.href, offset: there.offset)) {
        journal.acceptRevision();
        return;
      }
      await reader.useRemote();
      if (!_disposed) followed?.call(there);
      return;
    }
    if (reader.near(there) || _moving && !reader.ahead(there)) {
      journal.take(there);
      journal.acceptRevision();
      reader.changed = true;
      await reader.save();
      return;
    }
    if (!visible()) return;
    journal.take(there);
    await offer();
  }

  void dispose() {
    _disposed = true;
    WidgetsBinding.instance.removeObserver(this);
    reader.removeListener(moved);
    reader.waiting?.open.remove(reader.bookId);
    turn?.cancel();
    _retry?.cancel();
    playback.cancel();
    check.cancel();
  }
}

String _chapter(BuildContext context, ReadingSession r, Checkpoint place) {
  final names = BookNames(r, context.words);
  return names.chapterAt(names.section(place.href), place.offset);
}

void sayFollowed(BuildContext context, ReadingSession r, Checkpoint place) {
  final chapter = _chapter(context, r, place), words = context.words;
  toast(context, switch (place.device) {
    final device? => words.tvPlaceFollowedNamed(chapter, device),
    null => words.tvPlaceFollowed(chapter),
  });
}

Future<void> offerFurther(BuildContext context, ReadingSession reader) async {
  final there = reader.journal.remote;
  if (there == null) return;
  reader.pause();
  reader.stopVoice?.call();
  final ahead = reader.ahead(there);
  final chapter = _chapter(context, reader, there);
  final here = _chapter(context, reader, (
    href: reader.href,
    offset: reader.offset,
    revision: 0,
    device: null,
    at: null,
  ));
  final move = await showDialog<bool>(
    context: context,
    builder: (context) {
      final words = context.words;
      return AlertDialog(
        title: Text(words.tvPlaceTwo),
        content: Text(
          chapter != here
              ? switch (there.device) {
                  final device? => words.tvPlaceTwoNamed(device, chapter, here),
                  null => words.tvPlaceTwoBody(chapter, here),
                }
              : switch ((there.device, ahead)) {
                  (final device?, true) => words.tvPlaceOnNamed(device),
                  (final device?, false) => words.tvPlaceBackNamed(device),
                  (null, true) => words.tvPlaceOn,
                  (null, false) => words.tvPlaceBack,
                },
        ),
        actions: [
          CouchButton(
            words.readerChromeGoThere,
            null,
            () => Navigator.pop(context, true),
            first: ahead,
          ),
          CouchButton(
            words.tvPlaceStay,
            null,
            () => Navigator.pop(context, false),
            first: !ahead,
          ),
        ],
      );
    },
  );
  if (!context.mounted || reader.journal.remote != there) return;
  try {
    if (move == true) {
      await reader.useRemote();
    } else {
      reader.journal.acceptRevision();
      reader.changed = true;
      await reader.save();
    }
  } on ApiFailure catch (e) {
    if (context.mounted) toast(context, humanError(e));
  }
}
