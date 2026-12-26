import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/catch_ups.dart';
import '../../data/progress.dart' show Checkpoint;
import '../../data/voice_wire.dart' show VoicePurpose;
import '../../domain/test_me.dart';
import '../../ui/catch_up/read_on.dart';
import '../../ui/catch_up/turned.dart';
import '../chapter_name.dart';
import '../components.dart';
import '../corners/capsule.dart';
import '../front/cover_faces.dart';
import '../held_catch_up.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../live/talk.dart' show TalkReason;
import '../reading_session.dart';
import '../test_me/open.dart';
import 'talk.dart';
import 'visit.dart';
import 'voices.dart';
import 'words.dart';

class ReturnDesk extends ChangeNotifier {
  ReturnDesk(
    this.session,
    this.book,
    ReadingSession r,
    CatchUps source, {
    required bool resumed,
  }) : visit = ReturnVisit(r, book.id, source, resumed: resumed) {
    visit.addListener(_visited);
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
  Set<VoicePurpose> _purposes = const {};
  bool _closed = false, _tested = false;
  TestRound? test;

  HSLColor? get hue => _face.value?.hue;
  ReturnTalk? talk(ValueChanged<TalkReason> start) {
    if (!_purposes.contains(VoicePurpose.catchUp)) return null;
    final r = visit.r;
    return ReturnTalk(
      (purpose) => start((
        purpose: purpose,
        place: (
          href: r.edition.chapters[r.stopped.place.chapter],
          offset: r.stopped.place.offset,
        ),
      )),
      remembers: _purposes.contains(VoicePurpose.remember),
    );
  }

  void _visited() {
    if (!visit.leaf) {
      _tested = false;
      test = null;
    }
    if (visit.leaf && !_tested) {
      _tested = true;
      unawaited(_tests());
    }
    notifyListeners();
  }

  Future<void> _tests() async {
    final found = await testRoundFor(session, book);
    if (_closed || !visit.leaf) return;
    test = found;
    notifyListeners();
  }

  Future<void> _voices() async {
    final found = await purposesFor(session, book.id);
    if (_closed || found.isEmpty) return;
    _purposes = found;
    notifyListeners();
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
      : switch (visit.r.stopped.further) {
          final there? => _further(context, there),
          null => null,
        };

  Widget? _further(BuildContext context, Checkpoint there) {
    final r = visit.r, words = context.words;
    final section = r.edition.chapters.indexOf(there.href);
    if (section < 0) return null;
    final place = (section, there.offset), device = there.device;
    void go() => unawaited(_go(context));
    if (chapterHeard(r, place) case final number?) {
      return QuietCapsule(
        device == null
            ? words.catchUpFurther(number)
            : words.catchUpFurtherNamed(number, device),
        tap: go,
      );
    }
    final name = chapterTitleOf(r, place);
    final short = device == null
        ? words.catchUpElsewhere
        : words.catchUpElsewhereNamed(device);
    if (name.isEmpty) return QuietCapsule(short, tap: go);
    return FittingCapsule(
      device == null
          ? words.catchUpPlace(name)
          : words.catchUpPlaceNamed(name, device),
      short,
      tap: go,
    );
  }

  Future<void> _go(BuildContext context) async {
    try {
      await visit.r.stopped.goFurther();
    } on Object catch (error) {
      if (context.mounted) toast(context, humanError(error));
    }
  }

  void resumed() => unawaited(visit.r.stopped.lookElsewhere());

  @override
  void dispose() {
    _closed = true;
    _face.removeListener(notifyListeners);
    visit.dispose();
    super.dispose();
  }
}
