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
import 'linked_libraries.dart';
import 'owner_page.dart';
import 'pairing.dart';
import 'provider_sign_in.dart';

class ReaderSettings extends StatelessWidget {
  const ReaderSettings(this.session, {super.key});
  final LibrarySession session;
  @override
  Widget build(BuildContext context) => Subpage(
    'Settings',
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
              subtitle: const Text('Reading account'),
            ),
            if (session.downloads case final downloads?)
              ListTile(
                leading: const Icon(Icons.download_outlined),
                title: const Text('Saved books'),
                onTap: () => showPage<void>(context, SavedSettings(downloads)),
              ),
            if (session.notes.queue case final queue?)
              PendingNotes(queue, session.reader.name),
            if (StyleScope.of(context) != null)
              ListTile(
                leading: const Icon(Icons.auto_stories_outlined),
                title: const Text('Reading'),
                subtitle: const Text('Open books in, theme and text size'),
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
                title: const Text('Accessibility'),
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
                title: const Text('Home'),
                subtitle: const Text('Order of rows'),
                onTap: () => showPage<void>(
                  context,
                  const HomeSettings(),
                  location: const ReaderLocation(['settings', 'home'], 'Home'),
                ),
              ),
            ListTile(
              leading: const Icon(Icons.font_download_outlined),
              title: const Text('Fonts'),
              subtitle: const Text('Your reading typefaces'),
              onTap: () => showPage<void>(
                context,
                Typefaces(session.fonts),
                location: const ReaderLocation(['settings', 'fonts'], 'Fonts'),
              ),
            ),
            if (session.access.browser) ProviderSignIn(session.access),
            FutureBuilder(
              future: session.admin,
              builder: (c, s) => s.data == true
                  ? ListTile(
                      leading: const Icon(Icons.admin_panel_settings_outlined),
                      title: const Text('Administration'),
                      onTap: () => showPage<void>(
                        c,
                        OwnerPage(session.access, reader: true),
                        location: ReaderLocation.admin,
                      ),
                    )
                  : const SizedBox.shrink(),
            ),
            ListTile(
              leading: const Icon(Icons.tune),
              title: const Text('Preferences'),
              subtitle: const Text('Library, updates and quiet hours'),
              onTap: () => showPage<void>(context, SyncedPreferences(session)),
            ),
            ListTile(
              leading: const Icon(Icons.privacy_tip_outlined),
              title: const Text('Your data'),
              onTap: () => showPage<void>(context, YourData(session)),
            ),
            if (!session.api.isDisplay)
              ListTile(
                leading: const Icon(Icons.library_books_outlined),
                title: const Text('Your libraries'),
                onTap: () => showPage<void>(context, LibraryAccounts(session)),
              ),
            ListTile(
              leading: const Icon(Icons.mail_outline),
              title: const Text('Contact administrator'),
              onTap: () =>
                  showPage<void>(context, FeedbackPage(session.account)),
            ),
            if (!session.api.isDisplay)
              ListTile(
                leading: const Icon(Icons.tv),
                title: const Text('Devices'),
                onTap: () => showPage<void>(
                  context,
                  DevicesPage(session),
                  location: const ReaderLocation([
                    'settings',
                    'devices',
                  ], 'Devices'),
                ),
              ),
            ListTile(
              leading: const Icon(Icons.devices_outlined),
              title: const Text('Server'),
              subtitle: Text(session.api.server.host),
            ),
            if (!session.api.isDisplay) ArchiveActions(session),
            ListTile(
              leading: const Icon(Icons.article_outlined),
              title: const Text('Open source licenses'),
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
