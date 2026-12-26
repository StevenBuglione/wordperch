import 'package:material_ui/material_ui.dart';

import '../data/release.dart';
import '../data/wordperch_accounts.dart';
import 'accessibility.dart';
import 'account_preferences.dart';
import 'activity_page.dart';
import 'archive_actions.dart';
import 'components.dart';
import 'connections/credentials.dart';
import 'connections/library.dart';
import 'device_style.dart';
import 'download_controls.dart';
import 'finish_account.dart';
import 'i18n/language.dart';
import 'i18n/language_picker.dart';
import 'inbox.dart';
import 'library_session.dart';
import 'licences.dart';
import 'owner_page.dart' if (dart.library.js_interop) 'owner_web.dart';
import 'passkey_settings.dart';
import 'pending_notes.dart';
import 'provider_sign_in.dart';
import 'reader_exit.dart';
import 'session_host.dart';
import 'settings/frame.dart';
import 'settings/heading.dart';
import 'settings/item.dart';
import 'settings/menu.dart';
import 'settings/phone_settings.dart';
import 'settings/reading.dart';
import 'settings/summary.dart';
import 'settings/version.dart';
import 'settings/voice.dart';
import 'shelves.dart';
import 'slots.dart';
import 'tab_settings.dart';
import 'typefaces.dart';
import 'wide/settings.dart';

class ReaderSettings extends StatefulWidget {
  const ReaderSettings(
    this.session, {
    this.initial,
    this.start,
    required this.header,
    required this.notebook,
    required this.open,
    super.key,
  });
  final LibrarySession session;
  final String? initial;
  final SettingsStart? start;
  final Widget header;
  final BookAction open;
  final VoidCallback notebook;
  @override
  State<ReaderSettings> createState() => _ReaderSettingsState();
}

class _ReaderSettingsState extends State<ReaderSettings> {
  LibrarySession get session => widget.session;
  bool _framed = false;
  late final summary = SettingsSummary.load(
    session,
    StyleScope.of(context)?.settings,
  );

  @override
  Widget build(BuildContext context) {
    final display = displayOf(context);
    _framed =
        _framed ||
        display.roomy && ModalRoute.of(context) is! ModalBottomSheetRoute;
    if (_framed) return _beside(context);
    return display.mobile
        ? PhoneSettings(session, open: widget.open, initial: widget.initial)
        : _wide(context);
  }

  Widget _beside(BuildContext context) => WideSettings(
    start: widget.start,
    list: (chosen, choose) => PhoneSettings(
      session,
      open: widget.open,
      beside: (chosen: chosen, choose: choose),
    ),
    page: (row) => row.page(session, widget.open),
    place: (row) => row.location(context.words),
  );

  Widget _wide(BuildContext context) {
    final w = context.words;
    final style = StyleScope.of(context);
    final personal = !session.api.isDisplay;
    final asks = session.reader.canAsk && !session.offline;
    final name = session.reader.name;
    Widget group(List<Widget> rows) => Column(children: rows);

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
      PreferencePage(
        title,
        ListView(padding: const EdgeInsets.all(12), children: children),
      ),
      summary: summary,
    );
    return FutureBuilder(
      future: summary,
      builder: (context, snapshot) {
        final facts = snapshot.data ?? const SettingsSummary();
        return SettingsFrame(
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
                aiAccountsPage(session),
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
            simple('notes', w.settingsSectionNotes, Icons.edit_note_outlined, [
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
            ], summary: facts.notes),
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
                    detail: w.settingsAiLogNote,
                    disclose: true,
                    onTap: () => openPreference<void>(
                      context,
                      ReadingLog(session.account),
                    ),
                  ),
                ]),
              ]),
            if (personal)
              SettingsSection(
                'devices',
                w.settingsSectionDevices,
                Icons.devices_rounded,
                devicesPage(session),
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
              SyncedPreferences(session),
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
                  if (session.reader.finishAccount)
                    SettingsItem(
                      w.finishAccountTitle,
                      icon: Icons.person_add_alt,
                      onTap: () async {
                        final made = await finishAccount(
                          context,
                          session.api,
                          session.reader,
                        );
                        if (made && context.mounted) {
                          SessionHost.finish(context);
                        }
                      },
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
            if (session.access.holdsOwner && !session.offline)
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
                    onTap: () =>
                        openPreference<void>(c, FeedbackPage(session.account)),
                  ),
                ),
                SettingsItem(
                  w.clientOpenSourceLicenses,
                  icon: Icons.article_outlined,
                  onTap: () => showLicences(context),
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
        );
      },
    );
  }
}
