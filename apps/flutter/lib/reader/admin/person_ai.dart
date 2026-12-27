import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import 'common.dart';

class PersonAiSwitch extends StatefulWidget {
  const PersonAiSwitch(this.api, this.id, {super.key});
  final Api api;
  final String id;
  @override
  State<PersonAiSwitch> createState() => _PersonAiSwitchState();
}

class _PersonAiSwitchState extends State<PersonAiSwitch> {
  late Future<Json> request = widget.api.get(
    Operation.adminReaderPermissions,
    path: {'id': widget.id},
  );
  bool busy = false;

  Future<void> change(Json current, {required bool on}) async {
    final w = context.words;
    if (current['setBy'] == 'groups' &&
        !await confirm(
          context,
          w.serverGroupTitle,
          w.serverGroupBody,
          w.serverGroupYes,
        )) {
      return;
    }
    if (!mounted) return;
    setState(() => busy = true);
    try {
      final saved = await widget.api.get(
        Operation.changeAdminReaderPermissions,
        path: {'id': widget.id},
        body: {...current['permissions'] as Json, 'intelligence': on},
      );
      if (mounted) {
        setState(() {
          request = Future.value(saved);
        });
      }
    } on Object catch (error) {
      if (mounted) toast(context, humanError(error));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: request,
    builder: (context, found) {
      final value = found.data;
      final rights = value?['permissions'] as Json?;
      return SettingsSwitch(
        context.words.serverAllowAi,
        rights == null || busy ? null : (on) => change(value!, on: on),
        on: rights != null && rights['intelligence'] != false,
        detail: context.words.serverAllowAiNote,
        leading: const LiveTile(ServerPlace.ai),
      );
    },
  );
}
