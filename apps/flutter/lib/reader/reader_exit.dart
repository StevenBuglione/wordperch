import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/offline/kept_here.dart';
import '../data/tv_people.dart';
import 'account_controls.dart';
import 'admin/decision.dart';
import 'components.dart';
import 'couch/account.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'session_host.dart';

Future<bool> _agreed(
  BuildContext context,
  LibrarySession session, {
  bool everywhere = false,
}) async {
  if (displayOf(context).couch && !session.reader.finishAccount) {
    return askCouchDisconnect(context);
  }
  final kept = await _keptBy(session).chosen;
  if (!context.mounted) return false;
  final w = context.words, d = displayOf(context);
  final unfinished = session.reader.finishAccount;
  String told(String note) => kept ? '$note ${w.signOutKeptHere}' : note;
  final (title, note) = unfinished
      ? (w.finishAccountLeave, w.finishAccountLeaveNote)
      : everywhere
      ? (w.phoneSignOutEverywhereAsk, w.phoneSignOutEverywhereNote)
      : (
          w.phoneSignOutAsk,
          d.roomy ? w.widePhoneSignOutNote : w.phoneSignOutNote,
        );
  return await ownerDecision(
        context,
        title,
        told(note),
        w.settingsSignOut,
        destructive: true,
      ) ??
      false;
}

KeptHere _keptBy(LibrarySession session) =>
    KeptHere(session.api, session.reader.id, session.downloads);

Future<void> signOutReader(
  BuildContext context,
  LibrarySession session,
  VoidCallback finish, {
  bool everywhere = false,
}) async {
  final agreed = await _agreed(context, session, everywhere: everywhere);
  if (!agreed || !context.mounted) {
    return;
  }
  try {
    await session.alerts.forget();
    await session.api.signOut(everywhere: everywhere);
    await _keptBy(session).leave();
    if (context.mounted) finish();
  } on Object catch (e) {
    if (!context.mounted) return;
    unawaited(session.alerts.retryAfterFailedExit());
    toast(context, humanError(e));
  }
}

Future<void> changeReaderServer(
  BuildContext context,
  LibrarySession session,
  ServerChange change,
) async {
  if (session.reader.finishAccount && !await _agreed(context, session) ||
      !context.mounted) {
    return;
  }
  if (!await confirmChange(
        context,
        context.words.settingsChangeServerTitle,
        context.words.settingsChangeServerBody(session.api.server.host),
        context.words.settingsChange,
      ) ||
      !context.mounted) {
    return;
  }
  final reached = await leaveServer(session, SessionHost.peopleOf(context));
  await _keptBy(session).leave();
  change(unreached: !reached);
}

Future<bool> leaveServer(
  LibrarySession session,
  TvPeople? people, {
  Duration patience = const Duration(seconds: 3),
}) async {
  final quiet = _within(patience, session.alerts.forget(revoked: true));
  final reached =
      await (people?.leave(patience) ?? session.api.leave(patience));
  await quiet;
  return reached;
}

Future<void> _within(Duration patience, Future<void> work) async {
  try {
    await work.timeout(patience);
  } on Object catch (_) {}
}
