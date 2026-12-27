import 'package:material_ui/material_ui.dart';

import '../../data/ai_accounts.dart';
import '../../data/reading_models.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'account_question.dart';
import 'account_words.dart';
import 'left_access.dart';
import 'model_controls.dart';
import 'provider_tile.dart';
import 'sign_in.dart';
import 'sign_in_history.dart';

class PhoneAccountPage extends StatelessWidget {
  const PhoneAccountPage(
    this.account, {
    required this.remote,
    required this.list,
    required this.busy,
    required this.notice,
    required this.connect,
    required this.scan,
    required this.disconnect,
    required this.answer,
    required this.refresh,
    super.key,
  });
  final AiAccount account;
  final AiAccounts remote;
  final AccountList list;
  final bool busy;
  final String? notice;
  final VoidCallback connect, scan, disconnect, answer;
  final Future<void> Function() refresh;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final a = account;
    final here = list.personal && a.available;
    final removable =
        a.linked ||
        (a.key || a.disclosure != null) && a.state == 'needs_sign_in';
    final starts = here && a.canStart && !a.linked;
    final unsettled = list.unresolved.any(
      (left) => left.provider == a.id && securePage(left.page) != null,
    );
    return PhoneSettingsPage(a.label, [
      _Summary(a),
      if (notice case final message?)
        Padding(
          padding: const EdgeInsets.fromLTRB(20, 0, 20, 20),
          child: Semantics(
            liveRegion: true,
            child: text(
              message,
              15,
              color: Tones.of(context).notice,
              align: TextAlign.center,
            ),
          ),
        ),
      ...leftAccess(remote, list, refresh, only: a.id),
      if (starts || !here && a.canStart && !a.key)
        Padding(
          padding: const EdgeInsets.only(bottom: 28),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: 4,
            children: [
              FilledButton(
                onPressed: busy
                    ? null
                    : starts
                    ? connect
                    : scan,
                child: Text(
                  !starts
                      ? w.optionsAiScanTitle
                      : a.state == 'needs_sign_in'
                      ? a.action(w)
                      : w.optionsAiConnectButton,
                ),
              ),
              if (starts && !a.key)
                TextButton(
                  onPressed: busy ? null : scan,
                  child: Text(w.connectOtherDevice),
                ),
            ],
          ),
        ),
      if (a.linked && a.question != null) QuestionRow(a, busy ? null : answer),
      if (a.cost != null || a.privacy != null)
        PhoneGroup([
          if (a.privacy case final value?)
            PhoneRow(w.settingsWhatItReceives, subtitle: value),
          if (a.cost case final value?)
            PhoneRow(w.settingsWhoPays, subtitle: value),
        ]),
      if (here)
        ModelControls(
          ReadingModels(remote.api, remote.reader),
          account: a,
          key: ObjectKey(list),
        ),
      if (here && (a.key && a.linked || !unsettled))
        PhoneGroup([
          if (a.key && a.linked)
            SettingsItem(
              w.settingsReplaceKey,
              action: SettingAction.perform,
              onTap: busy ? null : connect,
            ),
          if (!unsettled)
            PhoneRow(
              w.connectManageAt(a.accessPage.host),
              disclosure: false,
              trailing: WpGlyph(
                Icons.open_in_new,
                size: 20,
                color: Tones.of(context).secondary,
              ),
              onTap: () => openProvider(context, a.accessPage),
            ),
        ]),
      if (list.personal) SignInHistory(a),
      if (here && removable)
        PhoneGroup([
          SettingsItem(
            a.removal(w),
            action: SettingAction.destructive,
            onTap: busy ? null : disconnect,
          ),
        ], footer: w.clientOnAllYourDevices),
    ]);
  }
}

class _Summary extends StatelessWidget {
  const _Summary(this.account);
  final AiAccount account;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final a = account;
    final detail = switch (a.state) {
      'signed_out' when a.key => w.optionsAiKeyIntro,
      'signed_out' => w.optionsAiSignInTo(a.domain),
      'needs_sign_in' when a.key => w.optionsAiRowNewKey(a.domain),
      'needs_sign_in' => w.optionsAiRowSignInAgain(a.domain),
      'other_account' => w.optionsAiRowOtherAccount(a.domain),
      _ => null,
    };
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 4, 20, 24),
      child: Column(
        children: [
          ProviderTile(a, side: 72),
          gap(14),
          text(
            a.status(w),
            20,
            weight: FontWeight.w600,
            align: TextAlign.center,
          ),
          if (detail != null) ...[
            gap(4),
            text(
              detail,
              15,
              color: muted,
              height: 1.3,
              align: TextAlign.center,
            ),
          ],
        ],
      ),
    );
  }
}
