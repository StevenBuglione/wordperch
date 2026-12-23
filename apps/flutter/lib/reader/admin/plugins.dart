import 'dart:async';
import 'dart:typed_data';

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:material_ui/material_ui.dart';

import '../../data/picker.dart'
    if (dart.library.js_interop) '../../data/web_picker.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'card.dart';
import 'common.dart';
import 'decision.dart';
import 'phone_style.dart';
import 'plugin_registry.dart';

const maxPluginBytes = 64 * 1024 * 1024;

typedef PluginPicker = Future<Uint8List?> Function();

Future<Uint8List?> pickPluginPackage() =>
    (Zone.current[pickPluginPackage] as PluginPicker?)?.call() ??
    pickFile('.wasm,application/wasm', maxPluginBytes);

bool javaArchive(Uint8List bytes) =>
    bytes.length >= 4 &&
    bytes[0] == 0x50 &&
    bytes[1] == 0x4b &&
    bytes[2] == 3 &&
    bytes[3] == 4;

String pluginRefusal(
  ReaderStrings words,
  ApiFailure failure, {
  bool java = false,
  String? detail,
}) => switch (failure) {
  ApiFailure(status: 413) => words.clientPluginPackagesCanBeUpTo64MB,
  ApiFailure(status: 415) || ApiFailure(code: 'invalid_plugin') when java =>
    words.clientJavaPluginsNoLongerRun,
  ApiFailure(code: 'expected_plugin_jar') =>
    words.clientYourServerCantInstallWebAssemblyPlugins,
  ApiFailure(status: 415) => words.clientChooseAWebAssemblyPluginPackage,
  ApiFailure(code: 'invalid_plugin') =>
    detail == null || detail.trim().isEmpty
        ? words.clientThisFileIsntAWordPerchPlugin
        : words.clientCouldntInstallThisPlugin(detail.trim()),
  _ => humanError(failure),
};

enum PluginPart { all, installed, custom }

class OwnerPlugins extends StatelessWidget {
  const OwnerPlugins(
    this.api, {
    super.key,
    this.pick = pickPluginPackage,
    this.web = kIsWeb,
    this.part = PluginPart.all,
  });
  final PluginPart part;
  final Api api;
  final bool web;
  final Future<Uint8List?> Function() pick;

  Future<void> install(ReaderStrings words, OwnerSectionState page) async {
    String? refusal;
    await page.change(() async {
      Uint8List? bytes;
      try {
        bytes = await pick();
        if (bytes == null || !page.mounted) return;
        final reply = await api.call(
          Operation.adminInstallPlugin,
          archive: bytes,
          allow: const {422},
        );
        if (reply.status != 422) return;
        Json problem = const {};
        try {
          problem = reply.object;
        } on ApiFailure catch (_) {}
        final code = problem['code'];
        final detail = problem['detail'];
        refusal = pluginRefusal(
          words,
          ApiFailure(422, code is String ? code : 'http_422'),
          java: javaArchive(bytes),
          detail: detail is String ? detail : null,
        );
      } on ApiFailure catch (e) {
        refusal = pluginRefusal(
          words,
          e,
          java: bytes != null && javaArchive(bytes),
        );
      }
    });
    if (refusal case final message? when page.mounted) {
      toast(page.context, message);
    }
  }

  @override
  Widget build(BuildContext context) => OwnerSection(
    api,
    Operation.getAdminPlugins,
    (c, data, page) {
      final plugins = items(data, 'plugins');
      final sources = part != PluginPart.installed;
      final installed = part != PluginPart.custom;
      final phone = part != PluginPart.all;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (sources)
            OwnerAction(
              context.words.clientInstallPlugin,
              Icons.add,
              () => install(context.words, page),
            ),
          if (data['developer'] case final Json developer
              when sources && (web || phone))
            panel([
              OwnerToggle(
                title: context.words.adminDeveloperPlugins,
                subtitle: [
                  if (developer['kept'] == true)
                    context.words.adminDeveloperPluginsKept,
                  context.words.adminDeveloperPluginsHelp,
                ].join(' '),
                value: developer['on'] == true,
                onChanged: (on) =>
                    page.send(Operation.setPluginDeveloper, body: {'on': on}),
              ),
            ]),
          if (part == PluginPart.custom)
            for (final plugin in plugins)
              if (plugin['status'] == 'AWAITING_APPROVAL')
                _Plugin(plugin, page, key: ValueKey(plugin['id'])),
          if (installed) ...[
            if (!phone) section(context.words.adminInstalled),
            if (plugins.isEmpty) empty(context.words.clientNoPluginsInstalled),
            for (final plugin in plugins)
              _Plugin(
                plugin,
                page,
                key: ValueKey((
                  plugin['id'],
                  plugin['version'],
                  plugin['status'],
                )),
              ),
          ],
          if (part == PluginPart.installed)
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(20, 10, 18, 0),
              child: text(
                context.words.serverPluginsNote,
                PhoneType.note,
                color: muted,
              ),
            ),
          if (sources) PluginRegistries(page),
        ],
      );
    },
  );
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
    final w = context.words;
    final all = await ownerDecision(
      context,
      '${waiting ? w.adminDeny : w.commonRemove} ${plugin['name']}?',
      waiting
          ? w.clientThePluginAndItsDataWillBe
          : w.clientYouCanKeepItsSavedDataFor,
      waiting ? w.adminDenyRemove : w.adminRemoveDeleteData,
      alternative: waiting ? null : w.commonRemove,
      destructive: true,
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
    final heading = CardHeading(plugin['name'] as String, [
      [
        plugin['author'] as String?,
        if (plugin['version'] case final String version) 'Version $version',
      ].nonNulls.join(' · '),
      pluginState(plugin['status'] as String),
    ]);
    return OwnerCard(
      heading,
      details: [
        if (plugin['reviewed'] == false)
          Text(context.words.adminPluginNotReviewed),
        if (plugin['problem'] case final String issue) Text(issue),
        if (waiting || open) ...[
          gap(12),
          if (plugin['description'] case final String description
              when description.isNotEmpty)
            Text(description),
          declaration(context, plugin),
          supplied(context, plugin),
          permissions(context, plugin),
          if (!waiting && settings.isNotEmpty)
            _Settings(settings, id, widget.page),
        ],
        if (waiting)
          actions([
            FilledButton(
              onPressed: () => widget.page.send(
                Operation.adminPluginApprove,
                id: id,
                body: {'permissions': plugin['permissions'] ?? <String>[]},
              ),
              child: Text(context.words.clientAllow),
            ),
            TextButton(
              style: destructiveStyle(context),
              onPressed: remove,
              child: Text(context.words.adminDeny),
            ),
          ]),
      ],
      choices: [
        if (!waiting) ...[
          OwnerChoice(
            open
                ? context.words.commonClose
                : settings.isEmpty
                ? context.words.adminPluginDetails
                : context.words.settingsTitle,
            settings.isEmpty ? Icons.info_outline : Icons.tune,
            () => setState(() => open = !open),
          ),
          if (plugin['status'] != 'INVALID')
            OwnerChoice(
              on ? context.words.adminTurnOff : context.words.adminTurnOn,
              on ? Icons.pause : Icons.play_arrow,
              () => widget.page.send(
                on ? Operation.adminPluginDisable : Operation.adminPluginEnable,
                id: id,
              ),
            ),
          OwnerChoice(
            context.words.commonRemove,
            Icons.delete_outline,
            remove,
            destructive: true,
          ),
        ],
      ],
    );
  }
}

String pluginState(String status) {
  final words = status.replaceAll('_', ' ').toLowerCase();
  return words.isEmpty ? '' : words[0].toUpperCase() + words.substring(1);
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
      return OwnerToggle(
        title: label,
        subtitle: spec['help'] as String?,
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
