import 'package:material_ui/material_ui.dart';

import '../../data/reader_automations.dart';
import '../../data/reader_grants.dart';
import '../../data/wordperch_accounts.dart';
import '../../domain/settings_map.dart';
import '../../kit.dart';
import '../account_enrollment.dart';
import '../connections/automations.dart';
import '../connections/grants.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../passkey_settings.dart';
import '../pending_notes.dart';
import '../primary_bar.dart';
import '../provider_sign_in.dart';
import '../reader_exit.dart';
import '../session_host.dart';
import '../slots.dart';
import 'heading.dart';
import 'item.dart';
import 'phone_data.dart';
import 'phone_rows.dart';

class PhoneAccountPage extends StatelessWidget {
  const PhoneAccountPage(this.session, {super.key});
  final LibrarySession session;

  void _leave(BuildContext context, {bool everywhere = false}) => signOutReader(
    context,
    session,
    () => SessionHost.finish(context),
    everywhere: everywhere,
  );

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final name = session.reader.name;
    final account = session.reader.wordPerchAccount;
    final online = !session.offline;
    final lock = appLockPage(session);
    final protection = [
      if (online && account && WordPerchAccounts(session.api).passkeys)
        PhoneRow(
          w.phonePasskeys,
          key: const ValueKey(PhoneSetting.passkeys),
          onTap: () => PasskeySettings.open(context, session.api),
        ),
      if (lock != null)
        PhoneRow(
          w.phoneAppLock,
          key: const ValueKey(PhoneSetting.appLock),
          onTap: () => openPreference<void>(context, Builder(builder: lock)),
        ),
    ];
    return PhoneSettingsPage(w.settingsAccount, [
      Padding(
        key: const ValueKey(PhoneSetting.profile),
        padding: const EdgeInsets.only(bottom: 30),
        child: Column(
          children: [
            ExcludeSemantics(child: AccountPortrait(name, 86)),
            const SizedBox(height: 10),
            text(name, 27, bold: true, tracking: -.5, align: TextAlign.center),
            text(w.clientReadingAccount, 18, color: muted),
          ],
        ),
      ),
      if (session.access.browser)
        ProviderSignIn(
          session.access,
          key: const ValueKey(PhoneSetting.providerSignIn),
        ),
      if (online && !account)
        FutureBuilder<bool>(
          future: session.localAccounts,
          builder: (context, snapshot) => snapshot.data == true
              ? PhoneGroup([
                  PhoneRow(
                    w.phoneAddSignIn,
                    key: const ValueKey(PhoneSetting.addSignIn),
                    onTap: () => openEnrollment(
                      context,
                      session.access,
                      EnrollmentKind.upgrade,
                    ),
                  ),
                ])
              : const SizedBox.shrink(),
        ),
      if (protection.isNotEmpty) PhoneGroup(protection),
      if (online)
        PhoneGroup([
          PhoneRow(
            w.settingsFeatureData,
            onTap: () => openPreference<void>(context, PhoneDataPage(session)),
          ),
          PhoneRow(
            w.phoneAdvanced,
            onTap: () => openPreference<void>(context, _Advanced(session)),
          ),
        ])
      else if (session.notes.queue case final queue?)
        PendingNotes(queue, name),
      if (online)
        PhoneGroup([
          SettingsItem(
            w.settingsSignOut,
            key: const ValueKey(PhoneSetting.signOut),
            action: SettingAction.perform,
            onTap: () => _leave(context),
          ),
          if (account)
            SettingsItem(
              w.phoneSignOutEverywhere,
              key: const ValueKey(PhoneSetting.signOutEverywhere),
              action: SettingAction.perform,
              onTap: () => _leave(context, everywhere: true),
            ),
        ]),
    ]);
  }
}

class _Advanced extends StatelessWidget {
  const _Advanced(this.session);
  final LibrarySession session;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return PhoneSettingsPage(w.phoneAdvanced, [
      PhoneGroup([
        PhoneRow(
          w.settingsAutomations,
          key: const ValueKey(PhoneSetting.automations),
          onTap: () => openPreference<void>(
            context,
            Automations(ReaderAutomations(session.api)),
          ),
        ),
        PhoneRow(
          w.settingsYourScripts,
          key: const ValueKey(PhoneSetting.scripts),
          onTap: () => openPreference<void>(
            context,
            GrantPage(
              session.api,
              ReaderGrant.script,
              agents: session.reader.canAsk,
            ),
          ),
        ),
      ], footer: w.phoneAdvancedNote),
    ]);
  }
}
