import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'package:flutter/material.dart';
import '../../data/picker.dart'
    if (dart.library.js_interop) '../../data/web_picker.dart';
import 'common.dart';
import 'plugin_registry.dart';

class OwnerPlugins extends StatelessWidget {
  const OwnerPlugins(this.api, {super.key});
  final Api api;
  @override
  Widget build(
    BuildContext context,
  ) => OwnerSection(api, Operation.getAdminPlugins, (c, data, page) {
    final plugins = items(data, 'plugins');
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        actions([
          OutlinedButton.icon(
            onPressed: () => page.change(() async {
              final bytes = await pickFile(
                '.jar,application/java-archive',
                64 * 1024 * 1024,
              );
              if (bytes != null && page.mounted) {
                await api.call(Operation.adminInstallPlugin, archive: bytes);
              }
            }),
            icon: const WpGlyph(Icons.add),
            label: Text(context.words.clientInstallPlugin),
          ),
        ]),
        section(context.words.adminInstalled),
        if (plugins.isEmpty) Text(context.words.clientNoPluginsInstalled),
        for (final plugin in plugins)
          _Plugin(
            plugin,
            page,
            key: ValueKey((plugin['id'], plugin['version'], plugin['status'])),
          ),
        PluginRegistries(page),
      ],
    );
  });
}

class _Plugin extends StatefulWidget {
  const _Plugin(this.plugin, this.page, {super.key});
  final Json plugin;
  final OwnerSectionState page;
  @override
  State<_Plugin> createState() => _PluginState();
}

class _PluginState extends State<_Plugin> {
  Json get plugin => widget.plugin;
  String get id => plugin['id'] as String;
  bool get waiting => plugin['status'] == 'AWAITING_APPROVAL';
  bool open = false;
  Future<void> remove() async {
    final all = await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        scrollable: true,
        title: Text('${waiting ? "Deny" : "Remove"} ${plugin['name']}?'),
        content: Text(
          waiting
              ? context.words.clientThePluginAndItsDataWillBe
              : context.words.clientYouCanKeepItsSavedDataFor,
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(c),
            child: Text(context.words.commonCancel),
          ),
          if (!waiting)
            TextButton(
              onPressed: () => Navigator.pop(c, false),
              child: Text(context.words.commonRemove),
            ),
          TextButton(
            onPressed: () => Navigator.pop(c, true),
            child: Text(
              waiting
                  ? context.words.adminDenyRemove
                  : context.words.adminRemoveDeleteData,
            ),
          ),
        ],
      ),
    );
    if (!mounted || all == null) return;
    await widget.page.change(() async {
      await widget.page.api.call(
        Operation.deleteAdminPluginsId,
        path: {'id': id},
        query: all ? {'deleteData': 'true'} : {},
      );
    });
  }

  @override
  Widget build(BuildContext context) {
    final on = plugin['status'] != 'DISABLED';
    final settings = items(plugin, 'settings');
    return panel([
      text('${plugin['name']} · ${plugin['version'] ?? ""}', 18, bold: true),
      Text(
        [
          plugin['author'],
          (plugin['status'] as String).replaceAll('_', ' ').toLowerCase(),
        ].nonNulls.join(' · '),
      ),
      if (plugin['problem'] case final String issue) Text(issue),
      if (waiting || open) ...[
        gap(12),
        Text(plugin['description'] as String? ?? ''),
        permissions(context, plugin),
        if (!waiting && settings.isNotEmpty)
          _Settings(settings, id, widget.page),
      ],
      actions([
        if (waiting)
          FilledButton(
            onPressed: () => widget.page.send(
              Operation.adminPluginApprove,
              id: id,
              body: {'permissions': plugin['permissions'] ?? <String>[]},
            ),
            child: Text(context.words.clientAllow),
          )
        else ...[
          TextButton(
            onPressed: () => setState(() => open = !open),
            child: Text(
              open
                  ? context.words.commonClose
                  : settings.isEmpty
                  ? context.words.adminPluginDetails
                  : context.words.settingsTitle,
            ),
          ),
          if (plugin['status'] != 'INVALID')
            TextButton(
              onPressed: () => widget.page.send(
                on ? Operation.adminPluginDisable : Operation.adminPluginEnable,
                id: id,
              ),
              child: Text(
                on ? context.words.adminTurnOff : context.words.adminTurnOn,
              ),
            ),
        ],
        TextButton(
          onPressed: remove,
          child: Text(
            waiting ? context.words.adminDeny : context.words.commonRemove,
          ),
        ),
      ]),
    ]);
  }
}

class _Settings extends StatefulWidget {
  const _Settings(this.fields, this.id, this.page);
  final List<Json> fields;
  final String id;
  final OwnerSectionState page;
  @override
  State<_Settings> createState() => _SettingsState();
}

class _SettingsState extends State<_Settings> {
  final values = <String, String>{};
  final editors = <String, TextEditingController>{};
  @override
  void initState() {
    super.initState();
    for (final field in widget.fields) {
      final spec = field['spec'] as Json;
      final key = spec['key'] as String;
      if (spec['type'] == 'BOOLEAN') {
        values[key] = field['value'] == 'true' ? 'true' : 'false';
      } else {
        editors[key] = TextEditingController(
          text: spec['type'] == 'SECRET' ? '' : field['value'] as String? ?? '',
        );
      }
    }
  }

  @override
  void dispose() {
    for (final e in editors.values) {
      e.dispose();
    }
    super.dispose();
  }

  Future<void> save() async {
    final ok = await widget.page.send(
      Operation.adminPluginSettings,
      id: widget.id,
      body: {
        'values': {
          ...values,
          for (final e in editors.entries)
            if (e.value.text.isNotEmpty) e.key: e.value.text,
        },
      },
    );
    if (!ok || !mounted) return;
    for (final field in widget.fields) {
      final spec = field['spec'] as Json;
      if (spec['type'] == 'SECRET') editors[spec['key']]?.clear();
    }
  }

  Widget control(Json entry) {
    final spec = entry['spec'] as Json;
    final key = spec['key'] as String;
    final secret = spec['type'] == 'SECRET';
    final label =
        '${spec['label']}${spec["required"] == true && entry["isSet"] != true ? " (required)" : ""}';
    if (values.containsKey(key)) {
      return SwitchListTile(
        contentPadding: EdgeInsets.zero,
        title: Text(label),
        subtitle: Text(spec['help'] as String? ?? ''),
        value: values[key] == 'true',
        onChanged: (v) => setState(() => values[key] = v.toString()),
      );
    }
    return TextField(
      controller: editors[key],
      obscureText: secret,
      enableSuggestions: !secret,
      autocorrect: false,
      decoration: InputDecoration(
        labelText: label,
        helperText: secret && entry['isSet'] == true
            ? 'Saved. Leave blank to keep it.'
            : spec['help'] as String?,
        helperMaxLines: 5,
      ),
    );
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      for (final field in widget.fields) control(field),
      actions([
        OutlinedButton(
          onPressed: save,
          child: Text(context.words.adminSaveSettings),
        ),
      ]),
    ],
  );
}
