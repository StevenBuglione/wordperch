import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/spoken_barrier.dart';
import '../chat/phone_sheet.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../notebook/one_task.dart';
import 'accounts.dart';
import 'missing_account.dart';
import 'problem_words.dart';

Future<void> connectAnAccount(
  BuildContext context,
  LibrarySession session, {
  String? reason,
}) {
  if (displayOf(context).touchTools) {
    return showChatSheet<void>(
      context,
      (w) => w.composerConnect,
      (_) => IntelligenceAccounts(
        session,
        fromChat: true,
        embedded: true,
        reason: reason,
      ),
    );
  }
  return showSpokenDialog<void>(
    context: context,
    builder: (context) => Dialog(
      backgroundColor: Tones.of(context).raised,
      child: SizedBox(
        width: 540,
        height: 640,
        child: Padding(
          padding: const EdgeInsets.all(18),
          child: IntelligenceAccounts(session, fromChat: true, reason: reason),
        ),
      ),
    ),
  );
}

bool _onPhone(BuildContext context, LibrarySession session) =>
    session.api.isDisplay || displayOf(context).couch;

void tellUnmade(BuildContext context, OneTask task, String otherwise) {
  final session = task.session;
  if (task.accountMissing) {
    return toast(
      context,
      _onPhone(context, session)
          ? '${missingAccount(context.words, null)} '
                '${context.words.aiAccountMissingOnPhone}'
          : missingAccount(context.words, null),
      action: _onPhone(context, session)
          ? null
          : (
              label: context.words.aiAccountChooseAnother,
              tap: () {
                if (context.mounted) unawaited(chooseAccount(context, session));
              },
            ),
    );
  }
  if (!task.needsAccount) {
    return toast(context, task.trouble ?? otherwise);
  }
  if (!session.reader.canAsk) return toast(context, aiTurnedOff);
  final words = context.words;
  if (_onPhone(context, session)) {
    return toast(context, words.clientConnectAnAIAccountOnYourPhone);
  }
  toast(
    context,
    words.clientNoAIAccountIsConnected,
    action: (
      label: words.composerConnect,
      tap: () {
        if (context.mounted) unawaited(connectAnAccount(context, session));
      },
    ),
  );
}

class NeedsAccount extends StatelessWidget {
  const NeedsAccount(
    this.session,
    this.line, {
    required this.connected,
    this.task,
    this.size = 16,
    super.key,
  });
  final LibrarySession session;
  final String line;
  final VoidCallback connected;
  final String? task;
  final double size;

  @override
  Widget build(BuildContext context) => task == null || !session.reader.canAsk
      ? _connect(context)
      : PickedAccount(
          session,
          task!,
          changed: connected,
          otherwise: _connect(context),
          size: size,
        );

  Widget _connect(BuildContext context) {
    final words = context.words, allowed = session.reader.canAsk;
    final elsewhere = _onPhone(context, session);
    Future<void> connect() async {
      await connectAnAccount(context, session, reason: line);
      if (context.mounted) connected();
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      spacing: 10,
      children: [
        text(
          !allowed
              ? aiTurnedOff
              : elsewhere
              ? '$line ${words.clientConnectAnAIAccountOnYourPhone}'
              : line,
          size,
          color: Tones.of(context).secondary,
          height: 1.4,
          phone: PhoneText.second,
        ),
        if (allowed && !elsewhere)
          action(words.composerConnect, Icons.auto_awesome_outlined, connect),
      ],
    );
  }
}
