import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/progress.dart';
import '../ui/glass_notice.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

typedef GoTo = Future<void> Function(int section, int offset);

const _untilTurned = Duration(days: 1);

void offerLibraryPlace(BuildContext context, ReadingSession r, GoTo go) {
  final offer = r.journal.progress.offer;
  if (offer == null ||
      r.look.offeredPlace == offer.readAt ||
      !r.edition.chapters.contains(offer.href)) {
    return;
  }
  r.look.rememberOffer(offer.readAt);
  final opened = (r.section, r.offset);
  final underWay = r.playing || r.speaking.value;
  final moves = Listenable.merge([r, r.speaking]);
  late final VoidCallback hide;
  late final VoidCallback follow;
  void stopFollowing() => moves.removeListener(follow);
  follow = () {
    if ((r.section, r.offset) == opened && !r.playing && !r.speaking.value) {
      return;
    }
    stopFollowing();
    WidgetsBinding.instance.addPostFrameCallback((_) => hide());
  };
  hide = showGlassNotice(
    context,
    _where(context.words, offer),
    stay: underWay ? null : _untilTurned,
    gone: stopFollowing,
    action: (
      label: context.words.readerContinueFromLibrary(offer.library),
      tap: () {
        stopFollowing();
        unawaited(_take(context, r, offer, go));
      },
    ),
  );
  if (!underWay) moves.addListener(follow);
}

String _where(ReaderStrings words, LibraryOffer offer) =>
    switch (offer.chapter) {
      final chapter? => words.readerPlaceInLibrary(
        offer.library,
        chapter,
        offer.percent,
      ),
      null => words.readerShareInLibrary(offer.library, offer.percent),
    };

Future<void> _take(
  BuildContext context,
  ReadingSession r,
  LibraryOffer offer,
  GoTo go,
) async {
  final before = (r.section, r.offset);
  Future<bool> move((int, int) target) async {
    if (!context.mounted) return false;
    final from = (r.section, r.offset);
    await go(target.$1, target.$2);
    if (!context.mounted || (r.section, r.offset) == from) return false;
    r.changed = true;
    await _keep(r);
    return true;
  }

  final there = (r.edition.chapters.indexOf(offer.href), offer.offset);
  if (!await move(there) || !context.mounted) return;
  showGlassNotice(
    context,
    context.words.readerAtLibraryPlace(offer.library),
    action: (
      label: context.words.voiceUndo,
      tap: () => unawaited(move(before)),
    ),
  );
}

Future<void> _keep(ReadingSession r) async {
  try {
    await r.save();
  } on Object {
    r.changed = true;
  }
}
