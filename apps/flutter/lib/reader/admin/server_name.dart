import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import '../settings/fresh.dart';
import 'common.dart';

class ServerNameRow extends StatefulWidget {
  const ServerNameRow(this.api, {super.key});
  final Api api;
  @override
  State<ServerNameRow> createState() => _ServerNameRowState();
}

class _ServerNameRowState extends State<ServerNameRow>
    with KeepsFresh<ServerNameRow> {
  String? name;

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  @override
  Future<void> look() => _load();

  Future<void> _load() async {
    try {
      final settings = await widget.api.get(Operation.adminSettings);
      if (mounted) setState(() => name = settings['name'] as String? ?? '');
    } on Object catch (_) {}
  }

  Future<void> _rename() async {
    final w = context.words;
    final input = await ownerForm(context, w.clientServerName, [
      OwnerField('name', w.adminName, value: name ?? ''),
    ]);
    if (input == null || input['name'] == name || !mounted) return;
    try {
      final saved = await widget.api.get(
        Operation.updateAdminSettings,
        body: {'name': input['name']},
      );
      if (mounted) {
        setState(() => name = saved['name'] as String? ?? input['name']);
      }
    } on Object catch (error) {
      if (mounted) toast(context, humanError(error));
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return SettingsLine(
      w.clientServerName,
      leading: const LiveTile(ServerPlace.name),
      value: name == '' ? w.serverNameMissing : name,
      open: name == null ? null : _rename,
    );
  }
}
