import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/reading_journal.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

class TvPlaces {
  TvPlaces(this.reader, this.visible, this.offer) {
    reader.addListener(moved);
    playback = Timer.periodic(const Duration(seconds: 10), (_) {
      if (reader.focus || reader.listening) unawaited(persist());
    });
    check = Timer.periodic(
      const Duration(seconds: 30),
      (_) => persist(compare: true),
    );
  }
  final ReadingSession reader;
  final bool Function() visible;
  final Future<void> Function() offer;
  late final Timer playback, check;
  Timer? turn;
  Location? last;
  bool _disposed = false, _busy = false;
  void moved() {
    if (_disposed) return;
    final point = (href: reader.href, offset: reader.offset);
    if (point == last) return;
    last = point;
    turn?.cancel();
    if (reader.focus || reader.listening || reader.original) return;
    turn = Timer(const Duration(milliseconds: 1500), persist);
  }

  Future<void> persist({bool compare = false}) async {
    if (_disposed || _busy || !visible()) return;
    _busy = true;
    try {
      if (compare) {
        await reader.journal.checkDisplay(reader.ahead);
      } else {
        await reader.save();
      }
      if (!_disposed && visible() && reader.journal.conflicted) await offer();
    } on ApiFailure catch (_) {
    } finally {
      _busy = false;
    }
  }

  void dispose() {
    _disposed = true;
    reader.removeListener(moved);
    turn?.cancel();
    playback.cancel();
    check.cancel();
  }
}

Future<void> offerFurther(BuildContext context, ReadingSession reader) async {
  final there = reader.journal.remote;
  if (there == null) return;
  reader.pause();
  reader.stopVoice?.call();
  final chapter = reader.edition.chapters.indexOf(there.href) + 1;
  final move = await showDialog<bool>(
    context: context,
    builder: (context) => AlertDialog(
      title: Text(context.words.clientFurtherOnAnotherDevice),
      content: Text('Chapter $chapter. Select to go there, Back to stay.'),
      actions: [
        FilledButton(
          autofocus: true,
          onPressed: () => Navigator.pop(context, true),
          child: Text(context.words.readerChromeGoThere),
        ),
      ],
    ),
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
