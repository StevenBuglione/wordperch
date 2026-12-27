import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/reader_automations.dart';
import '../../data/reader_grants.dart';
import '../account_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../linked_libraries.dart';
import '../plugins/views.dart';
import '../reader_exit.dart';
import '../session_host.dart';
import '../settings/heading.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'automations.dart';
import 'form.dart';
import 'grants.dart';

class LibraryConnections extends StatelessWidget {
  const LibraryConnections(this.session, {super.key});
  final LibrarySession session;
  @override
  Widget build(BuildContext context) {
    final api = session.api;
    final personal = !api.isDisplay && !displayOf(context).couch;
    final agents = session.reader.canAsk;
    Widget destination(String title, String description, Widget page) =>
        SettingsItem(
          title,
          detail: description,
          disclose: true,
          onTap: () => openPreference<void>(context, page),
        );
    Widget grant(ReaderGrant kind, String description) => destination(
      kind.title(context.words),
      description,
      GrantPage(api, kind, agents: agents),
    );
    return PreferencePage.flowing(
      context.words.settingsSectionLibrary,
      (context) => Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 720),
          child: ListView(
            padding:
                accountInsets(context, other: 18) + HeadingRoom.inset(context),
            children: [
              AccountGroup(context.words.settingsConnection, [
                SettingsItem(
                  context.words.settingsServer,
                  detail: api.server.host,
                ),
                if (SessionHost.serverChange(context) case final change?)
                  SettingsItem(
                    context.words.settingsUseOtherServer,
                    detail: context.words.settingsUseOtherServerNote,
                    disclose: true,
                    onTap: () => changeReaderServer(context, session, change),
                  ),
                if (personal)
                  destination(
                    context.words.settingsYourLibraries,
                    context.words.clientConnectAnotherLibraryAccount,
                    LibraryAccounts(session),
                  ),
              ]),
              if (!session.offline)
                PluginSurface(PluginViews(api, PluginSlot.settings)),
              if (personal) ...[
                AccountGroup(context.words.settingsOtherApps, [
                  grant(ReaderGrant.app, context.words.settingsReadingAppsNote),
                ]),
                AccountGroup(context.words.settingsYourPlugins, [
                  destination(
                    context.words.settingsPlugins,
                    context.words.clientTurnOnPluginsYourServerSOwner,
                    PluginList(ReaderPlugins(api)),
                  ),
                ]),
                AccountGroup(context.words.settingsYourAutomations, [
                  destination(
                    context.words.settingsAutomations,
                    context.words.settingsAutomationsNote,
                    Automations(ReaderAutomations(api)),
                  ),
                ]),
                if (agents)
                  AccountGroup(context.words.settingsYourAgents, [
                    grant(
                      ReaderGrant.agent,
                      context.words.clientLetAnAIAppLookUpYour,
                    ),
                  ]),
                AccountGroup(context.words.settingsYourScripts, [
                  grant(
                    ReaderGrant.script,
                    context.words.clientLetYourScriptsReadYourLibraryNotes,
                  ),
                ]),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

String _permission(ReaderStrings w, String value) => switch (value) {
  'library:read' => w.adminPluginMayLibraryRead,
  'storage' => w.adminPluginMayStorage,
  'folders:read' => w.connectMayFolders,
  'text:read' => w.connectMayText,
  _ when value.startsWith('network:') => w.adminPluginMayNetwork(
    value.substring(8),
  ),
  _ => value,
};

String _about(ReaderStrings w, Json row) => [
  if ((row['description'] ?? '') != '') row['description'],
  if ((row['publisher'] ?? '') != '') w.addingFromSource(row['publisher']),
  for (final p in row['permissions'] as List? ?? [])
    _permission(w, p as String),
].join('\n');

class PluginList extends StatelessWidget {
  const PluginList(this.plugins, {super.key});
  final ReaderPlugins plugins;
  @override
  Widget build(BuildContext context) => AccountPanel(
    displayOf(context).mobile
        ? context.words.phonePluginAccess
        : context.words.settingsPlugins,
    plugins.load,
    (c, list, change) => ListView(
      padding: flowInsets(c, const EdgeInsets.all(18)),
      children: [
        if (displayOf(context).mobile && list.isNotEmpty)
          PhoneGroup([
            for (final row in list)
              PhoneToggle(
                row['name'] as String,
                row['on'] == true,
                (on) =>
                    change(() => plugins.choose(list, row['id'] as String, on)),
                subtitle: _about(context.words, row),
              ),
          ], footer: context.words.clientAPluginRunsForYouOnlyWhile)
        else ...[
          AccountGroup(context.words.settingsPluginsAllowed, [
            if (list.isEmpty)
              ListTile(
                title: Text(context.words.settingsNoneYet),
                subtitle: Text(context.words.clientWhenYourServerSOwnerAllowsA),
              ),
            for (final row in list)
              SwitchListTile.adaptive(
                value: row['on'] == true,
                title: Text(row['name'] as String),
                subtitle: Text(_about(context.words, row)),
                onChanged: (on) =>
                    change(() => plugins.choose(list, row['id'] as String, on)),
              ),
          ]),
          Text(context.words.clientAPluginRunsForYouOnlyWhile),
        ],
      ],
    ),
  );
}
