import 'package:material_ui/material_ui.dart';

import '../data/release.dart';
import '../data/wordperch_accounts.dart';
import '../kit.dart';
import 'accessibility.dart';
import 'account_enrollment.dart';
import 'account_preferences.dart';
import 'activity_page.dart';
import 'archive_actions.dart';
import 'components.dart';
import 'connections/credentials.dart';
import 'connections/library.dart';
import 'device_style.dart';
import 'download_controls.dart';
import 'i18n/language.dart';
import 'i18n/language_picker.dart';
import 'inbox.dart';
import 'intelligence/accounts.dart';
import 'library_session.dart';
import 'owner_page.dart' if (dart.library.js_interop) 'owner_web.dart';
import 'pairing.dart';
import 'passkey_settings.dart';
import 'pending_notes.dart';
import 'primary_bar.dart';
import 'provider_sign_in.dart';
import 'reader_exit.dart';
import 'session_host.dart';
import 'settings/frame.dart';
import 'settings/heading.dart';
import 'settings/item.dart';
import 'settings/menu.dart';
import 'settings/phone_rows.dart';
import 'settings/reading.dart';
import 'settings/summary.dart';
import 'settings/version.dart';
import 'settings/voice.dart';
import 'shelves.dart';
import 'tab_settings.dart';
import 'typefaces.dart';

class ReaderSettings extends StatefulWidget {
  const ReaderSettings(
    this.session, {
    this.initial,
    required this.header,
    required this.notebook,
    required this.open,
    super.key,
  });
  final LibrarySession session;
  final String? initial;
  final Widget header;
  final BookAction open;
  final VoidCallback notebook;
  @override
  State<ReaderSettings> createState() => _ReaderSettingsState();
}

class _ReaderSettingsState extends State<ReaderSettings> {
  LibrarySession get session => widget.session;
  late final summary = SettingsSummary.load(
    session,
    StyleScope.of(context)?.settings,
  );

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final style = StyleScope.of(context);
    final personal = !session.api.isDisplay;
    final asks = session.reader.canAsk && !session.offline;
    final name = session.reader.name;
    final phone = displayOf(context).mobile;
    Widget group(List<Widget> rows, {String? footer}) =>
        phone ? PhoneGroup(rows, footer: footer) : Column(children: rows);

    SettingsSection simple(
      String id,
      String title,
      IconData icon,
      List<Widget> children, {
      String summary = '',
    }) => SettingsSection(
      id,
      title,
      icon,
      phone
          ? PhoneSettingsPage(title, children)
          : PreferencePage(
              title,
              ListView(padding: const EdgeInsets.all(12), children: children),
            ),
      summary: summary,
    );
    return FutureBuilder(
      future: summary,
      builder: (context, snapshot) {
        final facts = snapshot.data ?? const SettingsSummary();
        return FutureBuilder(
          future: session.admin,
          builder: (context, status) => SettingsFrame(
            [
              SettingsSection(
                'activity',
                w.settingsSectionYourReading,
                Icons.history_rounded,
                ActivityPage(session, widget.open),
                summary: facts.reading(w),
              ),
              if (style != null) ...[
                SettingsSection(
                  'reading',
                  w.settingsSectionReading,
                  Icons.menu_book_outlined,
                  ReadingSettingsPage(
                    focusProfile: displayOf(context).mobile
                        ? session.focusProfile
                        : null,
                    fonts: session.fonts,
                    downloads: session.downloads,
                  ),
                  summary: w.settingsWordsAMinute(style.settings.pace.wpm),
                  location: const ReaderLocation([
                    'settings',
                    'reading',
                  ], 'Reading'),
                ),
                SettingsSection(
                  'personalize',
                  w.settingsSectionPersonalize,
                  Icons.grid_view_rounded,
                  TabSettings(
                    chats: session.reader.canAsk,
                    account: session.account,
                  ),
                  summary: w.settingsPersonalizeSummary,
                ),
              ],
              if (asks)
                SettingsSection(
                  'intelligence',
                  w.settingsSectionIntelligence,
                  Icons.auto_awesome_outlined,
                  IntelligenceAccounts(session),
                  summary: w.settingsIntelligenceSummary,
                  location: const ReaderLocation([
                    'settings',
                    'intelligence',
                  ], 'Intelligence'),
                ),
              if (style != null)
                SettingsSection(
                  'voice',
                  asks ? w.settingsSectionVoiceAsk : w.settingsSectionVoice,
                  Icons.mic_none_rounded,
                  VoiceSettings(session, asks: asks),
                ),
              simple(
                'notes',
                w.settingsSectionNotes,
                Icons.edit_note_outlined,
                [
                  group([
                    if (facts.data != null) ...[
                      SettingsItem(
                        w.settingsNotes,
                        value: facts.count('notes').toString(),
                      ),
                      SettingsItem(
                        w.settingsHighlights,
                        value: facts.count('highlights').toString(),
                      ),
                    ],
                    SettingsItem(
                      w.settingsOpenNotebook,
                      disclose: true,
                      onTap: widget.notebook,
                    ),
                  ]),
                  if (session.notes.queue case final queue?)
                    PendingNotes(queue, name),
                  if (personal) ArchiveActions(session, includeDelete: false),
                ],
                summary: facts.notes,
              ),
              if (asks)
                simple('xray', w.settingsSectionXray, Icons.center_focus_weak, [
                  group([
                    SettingsItem(
                      w.settingsSpoilers,
                      detail: w.settingsSpoilersNote,
                    ),
                    SettingsItem(
                      w.settingsUpToChapter,
                      detail: w.settingsXrayNote,
                    ),
                    SettingsItem(
                      w.settingsAsk,
                      detail: w.settingsAskSpoilersNote,
                    ),
                  ]),
                  group([
                    SettingsItem(
                      w.settingsAiLog,
                      detail: phone ? null : w.settingsAiLogNote,
                      disclose: true,
                      onTap: () => openPreference<void>(
                        context,
                        ReadingLog(session.account),
                      ),
                    ),
                  ], footer: w.settingsAiLogNote),
                ]),
              if (personal)
                SettingsSection(
                  'devices',
                  w.settingsSectionDevices,
                  Icons.devices_rounded,
                  DevicesPage(session),
                  summary: facts.devices?.toString() ?? '',
                  location: const ReaderLocation([
                    'settings',
                    'devices',
                  ], 'Devices'),
                )
              else
                simple('tv', w.settingsThisTv, Icons.tv, [
                  group([SettingsItem(name, detail: w.settingsThisTvNote)]),
                ]),
              SettingsSection(
                'notifications',
                w.settingsSectionNotifications,
                Icons.notifications_none_rounded,
                SyncedPreferences(session, open: widget.open),
                summary: w.appTabInbox,
              ),
              if (style != null)
                SettingsSection(
                  'accessibility',
                  w.settingsSectionAccessibility,
                  Icons.accessibility_new,
                  const AccessibilityPage(),
                  location: const ReaderLocation([
                    'settings',
                    'accessibility',
                  ], 'Accessibility'),
                ),
              SettingsSection(
                'library',
                w.settingsSectionLibrary,
                Icons.dns_outlined,
                LibraryConnections(session),
                summary: style?.settings.serverName ?? 'Home Library',
              ),
              SettingsSection(
                'privacy',
                w.settingsSectionPrivacy,
                Icons.privacy_tip_outlined,
                YourData(session),
                summary: w.settingsPrivacySummary,
              ),
              if (!session.offline)
                SettingsSection(
                  'connections',
                  w.settingsSectionAccounts,
                  Icons.link,
                  ConnectedAccounts(session),
                  summary: w.settingsYourLibraries,
                ),
              simple('account', w.settingsAccount, Icons.person_outline, [
                if (phone)
                  Padding(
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
                        ),
                        text(w.clientReadingAccount, 18, color: muted),
                      ],
                    ),
                  )
                else
                  SettingsItem(name, detail: w.clientReadingAccount),
                if (session.access.browser) ProviderSignIn(session.access),
                if (style == null) ...[
                  group([
                    LanguagePicker(session.account),
                    SettingsItem(
                      w.settingsFonts,
                      onTap: () => showPage<void>(
                        context,
                        Typefaces(session.fonts),
                        location: const ReaderLocation([
                          'settings',
                          'fonts',
                        ], 'Fonts'),
                      ),
                    ),
                    if (session.downloads case final downloads?)
                      SettingsItem(
                        w.settingsSavedBooks,
                        onTap: () =>
                            showPage<void>(context, SavedSettings(downloads)),
                      ),
                  ]),
                ],
                if (personal && !session.offline) ...[
                  group([
                    if (session.reader.wordPerchAccount &&
                        WordPerchAccounts(session.api).passkeys)
                      SettingsItem(
                        'Passkeys',
                        icon: Icons.key_rounded,
                        onTap: () => PasskeySettings.open(context, session.api),
                      ),
                    if (!session.reader.wordPerchAccount)
                      FutureBuilder<bool>(
                        future: session.localAccounts,
                        builder: (context, snapshot) => snapshot.data == true
                            ? SettingsItem(
                                'Add WordPerch sign-in',
                                icon: Icons.person_add_alt,
                                onTap: () => openEnrollment(
                                  context,
                                  session.access,
                                  EnrollmentKind.upgrade,
                                ),
                              )
                            : const SizedBox.shrink(),
                      ),
                    if (session.reader.wordPerchAccount)
                      SettingsItem(
                        'Sign out everywhere',
                        action: SettingAction.perform,
                        icon: Icons.devices,
                        onTap: () => signOutReader(
                          context,
                          session,
                          () => SessionHost.finish(context),
                          everywhere: true,
                        ),
                      ),
                    SettingsItem(
                      w.settingsSignOut,
                      action: SettingAction.perform,
                      icon: Icons.logout,
                      onTap: () => signOutReader(
                        context,
                        session,
                        () => SessionHost.finish(context),
                      ),
                    ),
                  ]),
                  ArchiveActions(session, includeFiles: false),
                ],
              ]),
              if (status.data == true)
                SettingsSection(
                  'admin',
                  w.clientAdministration,
                  Icons.admin_panel_settings_outlined,
                  OwnerPage(session.access, reader: true),
                  location: ReaderLocation.admin,
                  external: true,
                ),
              simple('about', w.settingsSectionAbout, Icons.info_outline, [
                group([
                  Builder(
                    builder: (c) => SettingsItem(
                      w.clientContactAdministrator,
                      icon: Icons.mail_outline,
                      onTap: () => openPreference<void>(
                        c,
                        FeedbackPage(session.account),
                      ),
                    ),
                  ),
                  SettingsItem(
                    w.clientOpenSourceLicenses,
                    icon: Icons.article_outlined,
                    onTap: () => showLicensePage(
                      context: context,
                      applicationName: 'WordPerch',
                    ),
                  ),
                ]),
                VersionDetails(session.api),
              ], summary: appLabel),
            ],
            widget.header,
            name,
            initial: widget.initial,
            tvFooter: w.settingsTvVersion(
              appLabel,
              style?.settings.serverName ?? session.api.server.authority,
            ),
          ),
        );
      },
    );
  }
}
