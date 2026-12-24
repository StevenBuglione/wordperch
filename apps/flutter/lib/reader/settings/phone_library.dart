import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/reader_grants.dart';
import '../../data/vault.dart';
import '../../domain/settings_map.dart';
import '../connections/credentials.dart';
import '../connections/grants.dart';
import '../connections/library.dart';
import '../download_controls.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../linked_libraries.dart';
import '../plugins/views.dart';
import '../reader_exit.dart';
import '../session_host.dart';
import 'heading.dart';
import 'phone_rows.dart';
import 'series_visibility.dart';

class PhoneLibraryPage extends StatefulWidget {
  const PhoneLibraryPage(this.session, {super.key});
  final LibrarySession session;
  @override
  State<PhoneLibraryPage> createState() => _PhoneLibraryPageState();
}

class _PhoneLibraryPageState extends State<PhoneLibraryPage> {
  LibrarySession get session => widget.session;
  late Future<VaultList?> linked = _linked();

  bool _plugins = false;

  @override
  void initState() {
    super.initState();
    if (!session.offline) unawaited(_findPlugins());
  }

  Future<void> _findPlugins() async {
    var any = true;
    try {
      any = (await ReaderPlugins(session.api).load()).isNotEmpty;
    } on Object catch (_) {}
    if (mounted) setState(() => _plugins = any);
  }

  Future<VaultList?> _linked() async {
    if (session.offline) return null;
    try {
      return await ReaderVault(session.api, session.reader.id).list();
    } on Object catch (_) {
      return null;
    }
  }

  void reload() {
    if (mounted) setState(() => linked = _linked());
  }

  Future<void> libraries() async {
    await openPreference<void>(context, LibraryAccounts(session));
    reload();
  }

  Future<void> connect() async {
    if (await connectReaderLibrary(context, session) && mounted) {
      SessionHost.finish(context);
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final api = session.api;
    final online = !session.offline;
    final change = SessionHost.serverChange(context);
    return PhoneSettingsPage(w.phoneLibraryDownloads, [
      PhoneGroup([
        PhoneRow(
          w.settingsServer,
          key: const ValueKey(PhoneSetting.serverAddress),
          value: api.server.host,
        ),
        if (change != null)
          PhoneRow(
            w.settingsUseOtherServer,
            onTap: () => changeReaderServer(context, session, change),
          ),
      ]),
      FutureBuilder(
        future: linked,
        builder: (context, found) {
          final kavita = found.data?.kavita;
          return PhoneGroup([
            if (online)
              PhoneRow(
                w.settingsYourLibraries,
                key: const ValueKey(PhoneSetting.libraries),
                onTap: libraries,
              ),
            if (kavita != null || found.data?.acceptsKavita == true)
              KeyedSubtree(
                key: const ValueKey(PhoneSetting.kavitaAccount),
                child: kavita == null
                    ? PhoneRow(
                        w.kavitaConnect,
                        onTap: () => unawaited(connect()),
                      )
                    : VaultRow(session, kavita, reload, list: found.data),
              ),
            if (session.downloads case final downloads?)
              PhoneRow(
                w.settingsSavedBooks,
                key: const ValueKey(PhoneSetting.savedBooks),
                onTap: () =>
                    openPreference<void>(context, SavedSettings(downloads)),
              ),
          ]);
        },
      ),
      if (online) ...[
        SeriesVisibility(
          session,
          key: const ValueKey(PhoneSetting.missingVolumes),
        ),
        PhoneGroup([
          PhoneRow(
            w.phoneReadingApps,
            key: const ValueKey(PhoneSetting.readingApps),
            onTap: () => openPreference<void>(
              context,
              GrantPage(api, ReaderGrant.app, agents: session.reader.canAsk),
            ),
          ),
          if (_plugins)
            PhoneRow(
              w.phonePluginAccess,
              key: const ValueKey(PhoneSetting.plugins),
              onTap: () =>
                  openPreference<void>(context, PluginList(ReaderPlugins(api))),
            ),
        ]),
        PluginSurface(
          PluginViews(api, PluginSlot.settings),
          key: const ValueKey(PhoneSetting.pluginSettings),
        ),
      ],
    ]);
  }
}
