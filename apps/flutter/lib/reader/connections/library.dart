import '../reader_exit.dart';
import '../session_host.dart';
import '../plugins/views.dart';
import '../../data/reader_automations.dart';
import 'automations.dart';
import 'package:flutter/material.dart';
import '../../data/reader_grants.dart';
import '../account_controls.dart';
import '../components.dart';
import '../library_session.dart';
import '../linked_libraries.dart';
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
        ListTile(
          title: Text(title),
          subtitle: Text(description),
          trailing: const Icon(Icons.chevron_right),
          onTap: () => showPage<void>(context, page),
        );
    Widget grant(ReaderGrant kind, String description) => destination(
      kind.title,
      description,
      GrantPage(api, kind, agents: agents),
    );
    return Subpage(
      'Library and server',
      Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 720),
          child: ListView(
            padding: const EdgeInsets.all(18),
            children: [
              AccountGroup('Connection', [
                ListTile(
                  title: const Text('Server'),
                  subtitle: Text(api.server.host),
                ),
                if (SessionHost.serverChange(context) case final change?)
                  ListTile(
                    title: const Text('Use a different server'),
                    subtitle: const Text(
                      'Signs this device out of the current server.',
                    ),
                    trailing: const Icon(Icons.chevron_right),
                    onTap: () => changeReaderServer(context, session, change),
                  ),
                if (personal)
                  destination(
                    'Your libraries',
                    'Connect another library account.',
                    LibraryAccounts(session),
                  ),
              ]),
              if (!session.offline)
                PluginSurface(PluginViews(api, PluginSlot.settings)),
              if (personal) ...[
                AccountGroup('Other reading apps', [
                  grant(
                    ReaderGrant.app,
                    'Browse and download your books in another e-reader app with its own password.',
                  ),
                ]),
                AccountGroup('Your plugins', [
                  destination(
                    'Plugins',
                    'Turn on plugins your server’s owner allowed.',
                    _PluginList(ReaderPlugins(api)),
                  ),
                ]),
                AccountGroup('Your automations', [
                  destination(
                    'Automations',
                    'Send highlights, notes and finished books to an Obsidian folder, Readwise, a webhook or a plugin.',
                    Automations(ReaderAutomations(api)),
                  ),
                ]),
                if (agents)
                  AccountGroup('Your AI agents', [
                    grant(
                      ReaderGrant.agent,
                      'Let an AI app look up your books, notes and reading.',
                    ),
                  ]),
                AccountGroup('Your scripts', [
                  grant(
                    ReaderGrant.script,
                    'Let your scripts read your library, notes and progress, or add notes.',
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

String _permission(String value) => switch (value) {
  'library:read' => 'Read book titles and details in the library',
  'storage' => 'Keep its own data on your server',
  'text:read' => 'Read passages only as far as you’ve read',
  _ when value.startsWith('network:') =>
    'Send requests to ${value.substring(8)}',
  _ => value,
};

class _PluginList extends StatelessWidget {
  const _PluginList(this.plugins);
  final ReaderPlugins plugins;
  @override
  Widget build(BuildContext context) => AccountPanel(
    'Plugins',
    plugins.load,
    (c, list, change) => ListView(
      padding: const EdgeInsets.all(18),
      children: [
        AccountGroup('Plugins your server allows', [
          if (list.isEmpty)
            const ListTile(
              title: Text('None yet'),
              subtitle: Text(
                'When your server’s owner allows a plugin, it appears here for you to turn on.',
              ),
            ),
          for (final row in list)
            SwitchListTile.adaptive(
              value: row['on'] == true,
              title: Text(row['name'] as String),
              subtitle: Text(
                [
                  if ((row['description'] ?? '') != '') row['description'],
                  if ((row['publisher'] ?? '') != '')
                    'From ${row['publisher']}',
                  for (final p in row['permissions'] as List? ?? [])
                    _permission(p as String),
                ].join('\n'),
              ),
              onChanged: (on) =>
                  change(() => plugins.choose(list, row['id'] as String, on)),
            ),
        ]),
        const Text(
          'A plugin runs for you only while it’s on. Turning one off stops it at once. What it stored stays on your server.',
        ),
      ],
    ),
  );
}
