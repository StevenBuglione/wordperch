import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/location.dart';
import '../../data/wordperch_accounts.dart';
import '../../domain/settings_map.dart';
import '../../kit.dart';
import '../account_advanced.dart';
import '../finish_account.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../lock/app_lock_page.dart';
import '../passkey_settings.dart';
import '../pending_notes.dart';
import '../primary_bar.dart';
import '../provider_sign_in.dart';
import '../reader_exit.dart';
import '../session_host.dart';
import '../wide/settings_account.dart';
import 'choose_password.dart';
import 'heading.dart';
import 'pane.dart';
import 'phone_data.dart';
import 'phone_rows.dart';

class PhoneAccountPage extends StatelessWidget implements BroadSettings {
  const PhoneAccountPage(this.session, {super.key});
  final LibrarySession session;

  @override
  bool get broad => true;

  void _leave(BuildContext context, {bool everywhere = false}) => unawaited(
    signOutReader(
      context,
      session,
      () => SessionHost.finish(context),
      everywhere: everywhere,
    ),
  );

  Future<void> _finish(BuildContext context) async {
    final made = await finishAccount(context, session.api, session.reader);
    if (made && context.mounted) SessionHost.finish(context);
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final name = session.reader.name;
    final account = session.reader.wordPerchAccount;
    final online = !session.offline;
    final kind = switch (session.reader.username) {
      final username?
          when username.toLowerCase() != name.trim().toLowerCase() =>
        w.accountSignsInAs(username),
      _? => w.accountKind,
      null => w.clientReadingAccount,
    };
    void data() => unawaited(
      openPreference<void>(
        context,
        PhoneDataPage(session),
        location: SettingsPane.holds(context)
            ? ReaderLocation([
                'settings',
                dataLinks.first,
              ], w.settingsFeatureData)
            : null,
      ),
    );
    void advanced() =>
        unawaited(openPreference<void>(context, AccountAdvanced(session)));
    if (SettingsPane.holds(context)) {
      return WideAccount(session, kind, (
        finish: () => unawaited(_finish(context)),
        data: data,
        advanced: advanced,
        leave: () => _leave(context),
        leaveEverywhere: () => _leave(context, everywhere: true),
      ));
    }
    final protection = [
      if (online && account)
        PhoneRow(
          w.settingsPassword,
          key: const ValueKey(PhoneSetting.password),
          onTap: () => unawaited(
            choosePassword(
              context,
              session.access,
              session.reader.username ?? name,
            ),
          ),
        ),
      if (online && account && WordPerchAccounts(session.api).passkeys)
        PhoneRow(
          w.phonePasskeys,
          key: const ValueKey(PhoneSetting.passkeys),
          onTap: () => PasskeySettings.open(context, session.api),
        ),
      if (AppLockRow.offered(context))
        const AppLockRow(key: ValueKey(PhoneSetting.appLock)),
    ];
    return PhoneSettingsPage(w.settingsAccount, [
      Padding(
        key: const ValueKey(PhoneSetting.profile),
        padding: const EdgeInsets.only(bottom: 30),
        child: Column(
          children: [
            ExcludeSemantics(child: AccountPortrait(name, 86)),
            const SizedBox(height: 10),
            text(
              name,
              27,
              bold: true,
              tracking: -.5,
              align: TextAlign.center,
              phone: PhoneText.title,
              heading: true,
            ),
            text(
              kind,
              18,
              color: muted,
              align: TextAlign.center,
              phone: PhoneText.body,
            ),
          ],
        ),
      ),
      if (session.access.browser)
        ProviderSignIn(
          session.access,
          key: const ValueKey(PhoneSetting.providerSignIn),
        ),
      if (online && session.reader.finishAccount)
        PhoneGroup([
          PhoneRow(
            w.finishAccountTitle,
            key: const ValueKey(PhoneSetting.addSignIn),
            onTap: () => unawaited(_finish(context)),
          ),
        ]),
      if (protection.isNotEmpty) PhoneGroup(protection),
      if (online)
        PhoneGroup([
          PhoneRow(w.settingsFeatureData, onTap: data),
          PhoneRow(w.phoneAdvanced, onTap: advanced),
        ])
      else if (session.notes.queue case final queue?)
        PendingNotes(queue, name),
      if (online)
        PhoneGroup([
          PhoneSignOut(
            w.settingsSignOut,
            () => _leave(context),
            key: const ValueKey(PhoneSetting.signOut),
          ),
          if (account)
            PhoneSignOut(
              w.phoneSignOutEverywhere,
              () => _leave(context, everywhere: true),
              key: const ValueKey(PhoneSetting.signOutEverywhere),
            ),
        ]),
    ]);
  }
}
