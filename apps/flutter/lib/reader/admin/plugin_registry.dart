import 'package:material_ui/material_ui.dart';

import '../../data/marketplace.dart' show PluginRefusal;
import '../../ui/readable_text.dart';
import '../i18n/language.dart';
import 'agent_downloads.dart';
import 'common.dart';
import 'phone_style.dart';
import 'plugin_grants.dart';

String? _registryProblem(String code, ReaderStrings w) => switch (code) {
  'invalid_registry' => w.problemRegistry,
  'invalid_registry_key' => w.problemRegistryKey,
  'registry_exists' => w.problemRegistryAdded,
  'registry_unreachable' => w.problemRegistrySilent,
  'registry_unsigned' => w.problemRegistryUnsigned,
  'developer_plugins_off' => w.problemDeveloperPlugins,
  _ => null,
};

Future<T> _worded<T>(ReaderStrings w, Future<T> asked) =>
    asked.onError<ApiFailure>(
      (ApiFailure failure, _) =>
          throw PluginRefusal(failure.code, _registryProblem(failure.code, w)!),
      test: (failure) => _registryProblem(failure.code, w) != null,
    );

Widget declaration(BuildContext context, Json entry) {
  final declares = entry['declares'] as Json?;
  if (declares == null) return const SizedBox.shrink();
  final w = context.words;
  final provides = [
    for (final part in items(declares, 'provides')) part['contract'],
  ];
  final data = declares['data'] as Json?;
  return Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      if (provides.isNotEmpty) Text(w.adminPluginProvides(provides.join(', '))),
      if (data != null) ...[
        Text(w.adminPluginSends(data['sends'] as String)),
        Text(w.adminPluginTo(data['to'] as String)),
        Text(w.adminPluginKept(data['kept'] as String)),
        Text(switch (data['paidBy']) {
          'OWNER' => w.adminPluginPaidOwner,
          'READER' => w.adminPluginPaidReader,
          _ => w.adminPluginPaidNobody,
        }),
        if (data['signIn'] == 'OWNER_KEY') Text(w.adminPluginSignInOwner),
        if (data['signIn'] == 'READER') Text(w.adminPluginSignInReader),
        text(w.adminPluginOwnWords, 15, color: muted),
      ],
      gap(8),
    ],
  );
}

Widget supplied(BuildContext context, Json entry) {
  final runs = entry['runs'] as Json?;
  if (runs == null) return const SizedBox.shrink();
  final w = context.words;
  final vendor = runs['vendor'] as String;
  return Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Text(
        w.adminPluginRuns('${runs['name']} ${runs['version']}', vendor),
        style: const TextStyle(fontWeight: FontWeight.w600),
      ),
      Text(w.adminPluginRunsFrom(listText(runs['sources']))),
      Text(w.adminPluginRunsHosts(listText(runs['hosts']))),
      if (runs['signIn'] case final String page)
        Text(w.adminPluginRunsSignIn(page)),
      if (runs['notice'] != null) Text(w.adminAgentNotReviewed(vendor)),
      ProgramTerms(runs['terms'] as String),
      gap(8),
    ],
  );
}

Widget permissions(BuildContext context, Json entry) {
  final grants = (entry['permissions'] as List? ?? []).cast<String>();
  final added = entry['newPermissions'] as List? ?? [];
  return Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      if (grants.isEmpty) empty(context.words.clientNoPermissionsRequested),
      for (final grant in grants)
        Text(
          added.contains(grant)
              ? context.words.adminPermissionNew(
                  pluginMay(context.words, grant),
                )
              : pluginMay(context.words, grant),
        ),
    ],
  );
}

class PluginRegistries extends StatelessWidget {
  const PluginRegistries(this.outer, {super.key});
  final OwnerSectionState outer;
  Future<void> add(BuildContext c, OwnerSectionState page) async {
    final added = await ownerForm(
      c,
      (w) => w.adminAddRegistry,
      [
        OwnerField('label', (w) => w.adminName),
        OwnerField('url', (w) => w.clientRegistryURL),
        OwnerField('key', (w) => w.clientPublicSigningKey),
      ],
      detail: (w) => w.adminRegistryKeyNote,
      ok: (w) => w.adminAddRegistry,
      send: (values) async {
        try {
          await _worded(
            c.words,
            page.api.call(
              Operation.pluginRegistryAdd,
              body: {
                'label': values['label'],
                'url': values['url'],
                'publicKeys': [values['key']],
              },
            ),
          );
          return null;
        } on Object catch (e) {
          return (_) => humanError(e);
        }
      },
    );
    if (added != null && page.mounted) await page.reload();
  }

  @override
  Widget build(BuildContext context) => OwnerSection(
    outer.api,
    Operation.pluginRegistriesList,
    (c, data, page) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        section(context.words.clientPluginRegistries),
        for (final registry in items(data, 'registries'))
          _Registry(registry, page, outer, key: ValueKey(registry['id'])),
        OwnerAction(
          context.words.adminAddRegistry,
          Icons.add,
          () => add(c, page),
        ),
      ],
    ),
  );
}

class _Registry extends StatefulWidget {
  const _Registry(this.registry, this.page, this.outer, {super.key});
  final Json registry;
  final OwnerSectionState page, outer;
  @override
  State<_Registry> createState() => _RegistryState();
}

class _RegistryState extends State<_Registry> {
  Future<Json>? open;
  Map<String, String> get path => {'registry': widget.registry['id'] as String};
  void browse() {
    final listing = _worded(
      context.words,
      widget.page.api.get(Operation.pluginRegistryListing, path: path),
    );
    setState(() {
      open = listing..ignore();
    });
  }

  Future<void> install(Json entry) async {
    final w = context.words;
    await widget.page.change(() async {
      await _worded(
        w,
        widget.page.api.call(
          Operation.pluginRegistryInstall,
          path: path,
          body: {
            'plugin': entry['id'],
            'version': entry['version'],
            'permissions': entry['permissions'] ?? <String>[],
          },
        ),
      );
      if (mounted) {
        browse();
        await widget.outer.reload();
      }
    });
  }

  @override
  Widget build(BuildContext context) => panel([
    text(widget.registry['label'] as String, 17, bold: true),
    ReadableText(widget.registry['url'] as String),
    for (final key in items(widget.registry, 'keys'))
      Text('${key['id']} · ${dateAt(context, key['addedAt'] as int?)}'),
    actions([
      OutlinedButton(
        onPressed: open == null ? browse : () => setState(() => open = null),
        child: Text(
          open == null ? context.words.adminBrowse : context.words.commonClose,
        ),
      ),
      TextButton(
        style: destructiveStyle(context),
        onPressed: () async {
          if (await confirm(
            context,
            (w) => w.clientRemoveRegistry,
            (w) => w.clientInstalledPluginsWillStayOnTheServer,
            (w) => w.commonRemove,
            destructive: true,
          )) {
            await widget.page.send(Operation.pluginRegistryRemove, path: path);
          }
        },
        child: Text(context.words.commonRemove),
      ),
    ]),
    if (open != null)
      Pending(
        open!,
        (value) => Column(
          children: [
            for (final entry in items(value, 'plugins'))
              panel([
                text(
                  '${entry['name']} · ${entry['version']}',
                  16,
                  bold: true,
                  phone: PhoneText.body,
                ),
                Text('${entry['publisher']} · ${entry['description'] ?? ""}'),
                permissions(context, entry),
                if (entry['problem'] case final String issue) Text(issue),
                if (['install', 'update'].contains(entry['action']))
                  actions([
                    OutlinedButton(
                      onPressed: () => install(entry),
                      child: Text(
                        entry['action'] == 'install'
                            ? context.words.clientApproveAndInstall
                            : (entry['newPermissions'] as List? ?? []).isEmpty
                            ? context.words.adminUpdate
                            : context.words.clientApproveAndUpdate,
                      ),
                    ),
                  ])
                else
                  Text(
                    entry['action'] == 'installed'
                        ? context.words.adminInstalled
                        : context.words.settingsUnavailable,
                  ),
              ]),
          ],
        ),
        retry: browse,
      ),
  ]);
}
