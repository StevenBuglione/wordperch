import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/offline/platform_store.dart';
import '../data/offline/storage.dart';
import 'account_controls.dart';
import 'admin/decision.dart';
import 'components.dart';
import 'couch/account.dart';
import 'i18n/language.dart';
import 'intelligence/departure.dart';
import 'library_session.dart';

Future<bool> _agreed(
  BuildContext context, {
  required bool everywhere,
  required bool unfinished,
}) async {
  if (unfinished) {
    final w = context.words;
    return await ownerDecision(
          context,
          w.finishAccountLeave,
          w.finishAccountLeaveNote,
          w.settingsSignOut,
          destructive: true,
        ) ??
        false;
  }
  if (displayOf(context).couch) return askCouchDisconnect(context);
  if (displayOf(context).mobile) {
    final w = context.words;
    return await ownerDecision(
          context,
          everywhere ? w.phoneSignOutEverywhereAsk : w.phoneSignOutAsk,
          everywhere
              ? w.phoneSignOutEverywhereNote
              : displayOf(context).roomy
              ? w.widePhoneSignOutNote
              : w.phoneSignOutNote,
          w.settingsSignOut,
          destructive: true,
        ) ??
        false;
  }
  return !everywhere ||
      await confirmChange(
        context,
        'Sign out everywhere?',
        'All reader sessions will end, including this one. Paired displays will need to be linked again.',
        'Sign out',
      );
}

Future<void> signOutReader(
  BuildContext context,
  LibrarySession session,
  VoidCallback finish, {
  bool everywhere = false,
}) async {
  final agreed = await _agreed(
    context,
    everywhere: everywhere,
    unfinished: session.reader.finishAccount,
  );
  if (!agreed || !context.mounted) {
    return;
  }
  if (!await reviewOnExit(context, session, Departure.signOut) ||
      !context.mounted) {
    return;
  }
  try {
    await session.alerts.forget();
    await session.api.signOut(everywhere: everywhere);
    if (platformStore() case final store?) await rememberOwner(store, null);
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
  VoidCallback change,
) async {
  if (session.reader.finishAccount &&
          !await _agreed(context, everywhere: false, unfinished: true) ||
      !context.mounted) {
    return;
  }
  if (!await reviewOnExit(context, session, Departure.server) ||
      !context.mounted) {
    return;
  }
  if (!await confirmChange(
        context,
        context.words.settingsChangeServerTitle,
        'This signs you out of ${session.api.server.host} on this device. Your library stays on that server.',
        context.words.settingsChange,
      ) ||
      !context.mounted) {
    return;
  }
  try {
    if (platformStore() case final store?) await rememberOwner(store, null);
    if (context.mounted) change();
  } on Object catch (e) {
    if (context.mounted) toast(context, humanError(e));
  }
}
