import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/wordperch_accounts.dart';
import '../../domain/settings_map.dart';
import '../../kit.dart';
import '../../ui/worded_end.dart';
import '../../ui/wp_symbol.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../passkey_settings.dart';
import '../pending_notes.dart';
import '../primary_bar.dart';
import '../provider_sign_in.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import '../settings/choose_password.dart';
import '../settings/heading.dart';
import '../settings/pane.dart';
import 'settings_pill.dart';
import 'settings_sheet.dart';

typedef AccountSteps = ({
  VoidCallback finish,
  VoidCallback data,
  VoidCallback advanced,
  VoidCallback leave,
  VoidCallback leaveEverywhere,
});

class WideAccount extends StatelessWidget {
  const WideAccount(this.session, this.kind, this.steps, {super.key});
  final LibrarySession session;
  final String kind;
  final AccountSteps steps;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final reader = session.reader;
    final online = !session.offline;
    final account = online && reader.wordPerchAccount;
    final signingIn = [
      if (account)
        PillLine(
          w.settingsPassword,
          w.wideAccountChange,
          key: const ValueKey(PhoneSetting.password),
          detail: w.wideAccountPasswordNote,
          leading: const LiveTile(ServerPlace.signIn),
          () => unawaited(
            openSettingsForm<void>(
              context,
              ChoosePasswordPage(
                session.access,
                reader.username ?? reader.name,
              ),
            ),
          ),
        ),
      if (account && WordPerchAccounts(session.api).passkeys)
        PillLine(
          w.phonePasskeys,
          w.wideAccountManage,
          key: const ValueKey(PhoneSetting.passkeys),
          detail: w.wideAccountPasskeysNote,
          leading: const LiveTile(ServerPlace.permissions),
          () => unawaited(PasskeySettings.open(context, session.api)),
        ),
      if (online && reader.finishAccount)
        SettingsLine(
          w.finishAccountTitle,
          key: const ValueKey(PhoneSetting.addSignIn),
          leading: const LiveTile(ServerPlace.person),
          open: steps.finish,
        ),
      if (account)
        PillLine(
          w.phoneSignOutEverywhere,
          w.settingsSignOut,
          key: const ValueKey(PhoneSetting.signOutEverywhere),
          detail: w.wideAccountEverywhereNote,
          leading: const LiveTile(ServerPlace.devices),
          danger: true,
          steps.leaveEverywhere,
        ),
    ];
    final signs = [
      if (signingIn.isNotEmpty) SettingsGroup(signingIn),
      if (session.access.browser)
        ProviderSignIn(
          session.access,
          key: const ValueKey(PhoneSetting.providerSignIn),
        ),
    ];
    final kept = [
      if (online)
        SettingsGroup([
          SettingsLine(
            w.settingsFeatureData,
            detail: w.wideAccountDataNote,
            leading: const LiveTile(ServerPlace.storage),
            open: steps.data,
          ),
          SettingsLine(
            w.phoneAdvanced,
            detail: w.wideAccountAdvancedNote,
            leading: const LiveTile(ServerPlace.advanced),
            open: steps.advanced,
          ),
        ])
      else if (session.notes.queue case final queue?)
        PendingNotes(queue, reader.name),
    ];
    final counted = [if (online) _Kept(session, key: const ValueKey('kept'))];
    return PhoneSettingsPage(w.settingsAccount, [
      _Person(
        reader.name,
        kind,
        online ? steps.leave : null,
        key: const ValueKey(PhoneSetting.profile),
      ),
      if (signingIn.isEmpty)
        PaneColumns([...counted, ...signs], kept)
      else
        PaneColumns(signs, [...counted, ...kept]),
    ]);
  }
}

class _Person extends StatelessWidget {
  const _Person(this.name, this.kind, this.leave, {super.key});
  final String name, kind;
  final VoidCallback? leave;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, room) =>
        _row(context, stacksRows(context) && room.maxWidth < 600),
  );

  Widget _row(BuildContext context, bool under) => Padding(
    padding: const EdgeInsets.fromLTRB(4, 4, 4, 30),
    child: Row(
      spacing: 20,
      children: [
        ExcludeSemantics(child: AccountPortrait(name, 84)),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 3,
            children: [
              text(name, 27, bold: true, tracking: -.5, phone: PhoneText.title),
              text(kind, 17, color: muted, phone: PhoneText.body),
              if (leave case final run? when under)
                Padding(
                  padding: const EdgeInsets.only(top: 10),
                  child: _out(context, run),
                ),
            ],
          ),
        ),
        if (leave case final run? when !under) _out(context, run),
      ],
    ),
  );

  Widget _out(BuildContext context, VoidCallback run) => PillButton(
    context.words.settingsSignOut,
    run,
    danger: true,
    key: const ValueKey(PhoneSetting.signOut),
  );
}

class _Kept extends StatefulWidget {
  const _Kept(this.session, {super.key});
  final LibrarySession session;

  @override
  State<_Kept> createState() => _KeptState();
}

class _KeptState extends State<_Kept> {
  late final Future<Json> _data = widget.session.account.data();

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final numbers = MaterialLocalizations.of(context);
    return FutureBuilder(
      future: _data,
      builder: (context, found) {
        if (found.hasError) return const SizedBox.shrink();
        Widget tile(String key, String words, WpSymbol symbol, Color color) =>
            Expanded(
              child: _Count(
                switch (found.data?[key]) {
                  final int count => numbers.formatDecimal(count),
                  _ => found.hasData ? '0' : '',
                },
                words,
                symbol,
                color,
              ),
            );
        return Padding(
          padding: const EdgeInsets.only(bottom: 24),
          child: Column(
            spacing: 12,
            children: [
              Row(
                spacing: 12,
                children: [
                  tile(
                    'books',
                    w.adminStatBooks,
                    WpSymbol.library,
                    const Color(0xffff8b12),
                  ),
                  tile(
                    'notes',
                    w.settingsNotes,
                    WpSymbol.note,
                    const Color(0xffe8aa00),
                  ),
                ],
              ),
              Row(
                spacing: 12,
                children: [
                  tile(
                    'highlights',
                    w.settingsHighlights,
                    WpSymbol.highlighter,
                    const Color(0xffef3261),
                  ),
                  tile(
                    'asks',
                    w.wideAccountQuestions,
                    WpSymbol.sparkles,
                    const Color(0xff9b50ed),
                  ),
                ],
              ),
            ],
          ),
        );
      },
    );
  }
}

class _Count extends StatelessWidget {
  const _Count(this.count, this.words, this.symbol, this.color);
  final String count, words;
  final WpSymbol symbol;
  final Color color;

  @override
  Widget build(BuildContext context) => MergeSemantics(
    child: SettingsCard(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(18, 14, 18, 14),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 6,
          children: [
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Flexible(
                  child: Text(
                    count,
                    style: type(
                      28,
                      weight: FontWeight.w700,
                      tracking: -.6,
                      height: 1.15,
                      color: Tones.of(context).ink,
                    ),
                  ),
                ),
                PlainTile(symbol, color),
              ],
            ),
            text(words, PhoneText.second.size, tracking: -.1, color: muted),
          ],
        ),
      ),
    ),
  );
}
