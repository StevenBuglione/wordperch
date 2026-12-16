import 'tab_settings.dart';
import 'i18n/language.dart';
import 'i18n/language_picker.dart';
import 'reader_exit.dart';
import 'session_host.dart';
import 'connections/credentials.dart';
import 'intelligence/accounts.dart';
import 'archive_actions.dart';
import 'typefaces.dart';
import 'home_settings.dart';
import 'download_controls.dart';
import 'accessibility.dart';
import 'pending_notes.dart';
import 'device_style.dart';
import 'welcome.dart';
import 'package:flutter/material.dart';
import 'account_preferences.dart';
import 'components.dart';
import 'inbox.dart';
import 'library_session.dart';
import 'connections/library.dart';
import 'owner_page.dart';
import 'pairing.dart';
import 'provider_sign_in.dart';

class ReaderSettings extends StatelessWidget {
  const ReaderSettings(this.session, {super.key});
  final LibrarySession session;
  @override
  Widget build(BuildContext context) => Subpage(
    context.words.settingsTitle,
    Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 680),
        child: ListView(
          padding: const EdgeInsets.all(18),
          children: [
            ListTile(
              leading: const Icon(Icons.person_outline),
              title: Text(session.reader.name),
              subtitle: Text(context.words.clientReadingAccount),
              trailing: session.api.isDisplay || session.offline
                  ? null
                  : TextButton(
                      onPressed: () => signOutReader(
                        context,
                        session,
                        () => SessionHost.finish(context),
                      ),
                      child: Text(context.words.settingsSignOut),
                    ),
            ),
            LanguagePicker(session.account),
            if (StyleScope.of(context) != null)
              ListTile(
                leading: const Icon(Icons.tune),
                title: Text(context.words.settingsSectionPersonalize),
                onTap: () => showPage<void>(
                  context,
                  TabSettings(chats: session.reader.canAsk),
                ),
              ),
            if (session.downloads case final downloads?)
              ListTile(
                leading: const Icon(Icons.download_outlined),
                title: Text(context.words.settingsSavedBooks),
                onTap: () => showPage<void>(context, SavedSettings(downloads)),
              ),
            if (session.notes.queue case final queue?)
              PendingNotes(queue, session.reader.name),
            if (StyleScope.of(context) != null)
              ListTile(
                leading: const Icon(Icons.auto_stories_outlined),
                title: Text(context.words.settingsSectionReading),
                subtitle: Text(context.words.clientOpenBooksInThemeAndTextSize),
                onTap: () => showPage<void>(
                  context,
                  const ReadingSettingsPage(),
                  location: const ReaderLocation([
                    'settings',
                    'reading',
                  ], 'Reading'),
                ),
              ),
            if (StyleScope.of(context) != null)
              ListTile(
                leading: const Icon(Icons.accessibility_new),
                title: Text(context.words.settingsSectionAccessibility),
                onTap: () => showPage<void>(
                  context,
                  const AccessibilityPage(),
                  location: const ReaderLocation([
                    'settings',
                    'accessibility',
                  ], 'Accessibility'),
                ),
              ),
            if (StyleScope.of(context) != null)
              ListTile(
                leading: const Icon(Icons.home_outlined),
                title: Text(context.words.settingsHome),
                subtitle: Text(context.words.settingsRowOrder),
                onTap: () => showPage<void>(
                  context,
                  const HomeSettings(),
                  location: const ReaderLocation(['settings', 'home'], 'Home'),
                ),
              ),
            ListTile(
              leading: const Icon(Icons.font_download_outlined),
              title: Text(context.words.settingsFonts),
              subtitle: Text(context.words.clientYourReadingTypefaces),
              onTap: () => showPage<void>(
                context,
                Typefaces(session.fonts),
                location: const ReaderLocation(['settings', 'fonts'], 'Fonts'),
              ),
            ),
            if (session.access.browser) ProviderSignIn(session.access),
            if (!session.offline)
              ListTile(
                leading: const Icon(Icons.link),
                title: Text(context.words.settingsSectionAccounts),
                subtitle: const Text('Kavita'),
                onTap: () =>
                    showPage<void>(context, ConnectedAccounts(session)),
              ),
            FutureBuilder(
              future: session.admin,
              builder: (c, s) => s.data == true
                  ? ListTile(
                      leading: const Icon(Icons.admin_panel_settings_outlined),
                      title: Text(context.words.clientAdministration),
                      onTap: () => showPage<void>(
                        c,
                        OwnerPage(session.access, reader: true),
                        location: ReaderLocation.admin,
                      ),
                    )
                  : const SizedBox.shrink(),
            ),
            if (session.reader.canAsk && !session.offline)
              ListTile(
                leading: const Icon(Icons.auto_awesome_outlined),
                title: Text(context.words.settingsSectionIntelligence),
                subtitle: Text(context.words.clientAIAccountsAndPermissions),
                onTap: () => showPage<void>(
                  context,
                  IntelligenceAccounts(session),
                  location: const ReaderLocation([
                    'settings',
                    'intelligence',
                  ], 'Intelligence'),
                ),
              ),
            ListTile(
              leading: const Icon(Icons.tune),
              title: Text(context.words.clientPreferences),
              subtitle: Text(context.words.clientLibraryUpdatesAndQuietHours),
              onTap: () => showPage<void>(context, SyncedPreferences(session)),
            ),
            ListTile(
              leading: const Icon(Icons.privacy_tip_outlined),
              title: Text(context.words.settingsFeatureData),
              onTap: () => showPage<void>(context, YourData(session)),
            ),
            ListTile(
              leading: const Icon(Icons.dns_outlined),
              title: Text(context.words.settingsSectionLibrary),
              subtitle: Text(session.api.server.host),
              onTap: () => showPage<void>(context, LibraryConnections(session)),
            ),
            ListTile(
              leading: const Icon(Icons.mail_outline),
              title: Text(context.words.clientContactAdministrator),
              onTap: () =>
                  showPage<void>(context, FeedbackPage(session.account)),
            ),
            if (!session.api.isDisplay)
              ListTile(
                leading: const Icon(Icons.tv),
                title: Text(context.words.settingsSectionDevices),
                onTap: () => showPage<void>(
                  context,
                  DevicesPage(session),
                  location: const ReaderLocation([
                    'settings',
                    'devices',
                  ], 'Devices'),
                ),
              ),

            if (!session.api.isDisplay) ArchiveActions(session),
            ListTile(
              leading: const Icon(Icons.article_outlined),
              title: Text(context.words.clientOpenSourceLicenses),
              onTap: () => showLicensePage(
                context: context,
                applicationName: 'WordPerch',
              ),
            ),
          ],
        ),
      ),
    ),
  );
}
