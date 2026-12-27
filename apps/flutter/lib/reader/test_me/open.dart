import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/catch_up.dart';
import '../../domain/test_me.dart';
import '../../ui/adaptive.dart';
import '../library_session.dart';
import '../sound_room.dart';
import 'couch/page.dart';
import 'page.dart';

Future<TestRound?> testRoundFor(
  LibrarySession session,
  CatalogBook book, {
  TestRound? unanswered,
}) async {
  final source = session.testRounds;
  if (source == null || book.loan != null) return null;
  if (session.offline) return unanswered;
  try {
    return await source.round(book.id);
  } on Object catch (_) {
    return unanswered;
  }
}

typedef TestLeft = ({BookLine? line});

Future<TestLeft?> openTestMe(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
  TestRound round, {
  bool reads = false,
}) async {
  final source = session.testRounds;
  if (source == null) return null;
  final still = MediaQuery.disableAnimationsOf(context);
  final couch = televisionOf(context);
  return Navigator.of(context).push<TestLeft>(
    PageRouteBuilder(
      transitionDuration: Duration(milliseconds: still ? 0 : 520),
      reverseTransitionDuration: Duration(milliseconds: still ? 0 : 320),
      pageBuilder: (_, _, _) => couch
          ? CouchTestPage(session, book, source, round)
          : SoundRoom(TestPage(session, book, source, round, reads: reads)),
      transitionsBuilder: (_, shown, _, child) =>
          FadeTransition(opacity: shown, child: child),
    ),
  );
}
