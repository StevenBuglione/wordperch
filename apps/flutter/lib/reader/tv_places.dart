import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/progress.dart';
import '../data/reading_journal.dart';
import 'components.dart';
import 'contents/names.dart';
import 'devices/words.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

class TvPlaces with WidgetsBindingObserver {
  TvPlaces(
    this.reader,
    this.visible,
    this.ask, {
    this.followed,
    this.went,
    this.failed,
  }) {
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
  static const again = Duration(seconds: 5), wayBack = Duration(seconds: 10);
  final ReadingSession reader;
  final bool Function() visible;
  final Future<bool?> Function(Checkpoint there) ask;
  final void Function(Checkpoint place, {required bool begun})? followed;
  final VoidCallback? went;
  final ValueChanged<ApiFailure>? failed;
  VoidCallback? goOn;
  late final Timer playback, check;
  Timer? turn, _retry, _forget;
  Location? last, _unanswered;
  ({int section, int offset})? _from;
  bool _disposed = false, _busy = false, _wake = false;

  Location get _here => (href: reader.href, offset: reader.offset);
  bool get _moving => reader.playing || reader.speaking.value;

  void moved() {
    if (_disposed) return;
    final point = _here;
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
    final journal = reader.journal, begun = reader.journal.begun;
    if (_unanswered case final left?) {
      if (begun || left == _here && !_moving) return;
      return _keep(there);
    }
    if (!reader.changed && !_moving) {
      if (!visible()) return;
      journal.take(there);
      if (_here == (href: there.href, offset: there.offset)) {
        journal.acceptRevision();
        return;
      }
      await reader.useRemote();
      if (!_disposed) followed?.call(there, begun: begun);
      return;
    }
    if (reader.near(there) || _moving && !begun && !reader.ahead(there)) {
      return _keep(there);
    }
    if (!visible()) return;
    journal.take(there);
    await _choose(there);
  }

  Future<void> _keep(Checkpoint there) async {
    _unanswered = null;
    reader.journal
      ..take(there)
      ..acceptRevision();
    reader.changed = true;
    await reader.save();
  }

  bool _hold() {
    final moving = _moving;
    reader.pause();
    reader.stopVoice?.call();
    return moving;
  }

  Future<void> _choose(Checkpoint there) async {
    final moving = _hold();
    final goes = await ask(there);
    if (_disposed || reader.journal.remote != there) return;
    switch (goes) {
      case null:
        _unanswered = _here;
        return;
      case false:
        await _keep(there);
      case true:
        final from = (section: reader.section, offset: reader.offset);
        try {
          await reader.useRemote();
        } on ApiFailure catch (e) {
          failed?.call(e);
          rethrow;
        }
        if (_disposed) return;
        _from = from;
        _forget = Timer(wayBack, () => _from = null);
        went?.call();
    }
    if (moving && !_disposed) goOn?.call();
  }

  bool goBack() {
    final from = _from;
    if (from == null) return false;
    _from = null;
    _forget?.cancel();
    unawaited(_return(from));
    return true;
  }

  Future<void> _return(({int section, int offset}) from) async {
    final moving = _hold();
    try {
      await reader.load(from.section, from.offset);
    } on ApiFailure catch (e) {
      failed?.call(e);
      return;
    }
    if (_disposed) return;
    reader.changed = true;
    await persist();
    if (moving && !_disposed) goOn?.call();
  }

  void dispose() {
    _disposed = true;
    WidgetsBinding.instance.removeObserver(this);
    reader.removeListener(moved);
    reader.waiting?.open.remove(reader.bookId);
    turn?.cancel();
    _retry?.cancel();
    _forget?.cancel();
    playback.cancel();
    check.cancel();
  }
}

String _chapter(BuildContext context, ReadingSession r, Checkpoint place) {
  final names = BookNames(r, context.words);
  return names.chapterAt(names.section(place.href), place.offset);
}

void sayFollowed(
  BuildContext context,
  ReadingSession r,
  Checkpoint place, {
  required bool begun,
}) {
  final chapter = _chapter(context, r, place), words = context.words;
  if (begun) return toast(context, words.placeBegunFollowed(chapter));
  toast(context, switch (deviceSaid(words, place.device)) {
    final device? => words.tvPlaceFollowedNamed(chapter, device),
    null => words.tvPlaceFollowed(chapter),
  });
}
