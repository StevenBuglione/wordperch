import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api/calls.g.dart';
import '../../data/catalog.dart';
import '../../data/catch_ups.dart';
import '../../data/voice_wire.dart' show VoicePurpose;
import '../../ui/catch_up/read_on.dart';
import '../../ui/catch_up/turned.dart';
import '../front/cover_faces.dart';
import '../held_catch_up.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../live/talk.dart' show TalkReason;
import '../reading_session.dart';
import 'talk.dart';
import 'visit.dart';
import 'words.dart';

class ReturnDesk extends ChangeNotifier {
  ReturnDesk(
    this.session,
    this.book,
    ReadingSession r,
    CatchUps source, {
    required bool resumed,
  }) : visit = ReturnVisit(r, book.id, source, resumed: resumed) {
    visit.addListener(notifyListeners);
    _face.addListener(notifyListeners);
    unawaited(visit.begin());
    unawaited(_voices());
  }

  static ReturnDesk? of(
    LibrarySession session,
    CatalogBook book,
    ReadingSession r, {
    required bool resumed,
  }) {
    final source = session.catchUps;
    if (source == null || session.offline) return null;
    if (book.loan != null || r.original) return null;
    return ReturnDesk(session, book, r, source, resumed: resumed);
  }

  final LibrarySession session;
  final CatalogBook book;
  final ReturnVisit visit;
  final turned = GlobalKey<TurnedLeafState>();
  late final _face = CoverFaces.of(session).watch(CoverRef.of(book));
  Set<String> _purposes = const {};
  bool _closed = false;

  HSLColor? get hue => _face.value?.hue;
  bool _can(VoicePurpose purpose) => _purposes.contains(purpose.wire);

  ReturnTalk? talk(ValueChanged<TalkReason> start) {
    if (!_can(VoicePurpose.catchUp)) return null;
    final r = visit.r;
    return ReturnTalk(
      (purpose) => start((
        purpose: purpose,
        place: (
          href: r.edition.chapters[r.place.chapter],
          offset: r.place.offset,
        ),
      )),
      remembers: _can(VoicePurpose.remember),
    );
  }

  Future<void> _voices() async {
    if (!session.reader.canAsk) return;
    try {
      final found = await ApiCalls(
        session.api,
      ).getVoiceAvailability(book: book.id, reader: session.reader.id);
      if (_closed) return;
      _purposes = {...?found.purposes};
      notifyListeners();
    } on Object catch (_) {}
  }

  HeldCatchUp? held(BuildContext context) {
    final found = visit.found;
    if (found == null || !visit.offered) return null;
    return HeldCatchUp(
      ReturnWords(context.words).about(found, told: visit.told),
      () => unawaited(visit.open()),
    );
  }

  Widget? foot(BuildContext context) => visit.leaf
      ? ReadOnButton(
          context.words.catchUpReadOn,
          () => turned.currentState?.turn(),
        )
      : null;

  @override
  void dispose() {
    _closed = true;
    _face.removeListener(notifyListeners);
    visit.dispose();
    super.dispose();
  }
}
