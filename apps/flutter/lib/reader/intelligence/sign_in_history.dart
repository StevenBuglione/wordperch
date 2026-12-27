import 'package:material_ui/material_ui.dart';

import '../../data/api/models.g.dart' as wire;
import '../../domain/ai_account.dart';
import '../admin/common.dart' show dateAt;
import '../components.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';

class SignInHistory extends StatelessWidget {
  const SignInHistory(this.account, {super.key});
  final AiAccount account;

  String _said(ReaderStrings w, wire.AiSignInEventWhat what) => switch (what) {
    wire.AiSignInEventWhat.signedIn =>
      account.key ? w.aiHistoryKeyIn : w.aiHistoryIn,
    wire.AiSignInEventWhat.signedOut =>
      account.key ? w.aiHistoryKeyOut : w.aiHistoryOut,
    wire.AiSignInEventWhat.refused =>
      account.key
          ? w.aiHistoryKeyRefused(account.label)
          : w.aiHistoryRefused(account.label),
  };

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final events = account.history;
    if (events.isEmpty) return const SizedBox.shrink();
    if (displayOf(context).mobile) {
      return PhoneGroup(title: w.aiHistoryTitle, [
        for (final event in events)
          PhoneRow(_said(w, event.what), subtitle: dateAt(context, event.at)),
      ]);
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(header: true, child: ListTile(title: Text(w.aiHistoryTitle))),
        for (final event in events)
          ListTile(
            title: Text(_said(w, event.what)),
            subtitle: Text(dateAt(context, event.at) ?? ''),
          ),
      ],
    );
  }
}
