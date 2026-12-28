import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/server_care.dart';
import '../../domain/server_matter.dart';
import '../i18n/language.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import '../settings/fresh.dart';
import 'common.dart';
import 'server_words.dart';

class OpenTroubles extends StatefulWidget {
  const OpenTroubles(this.api, {super.key});
  final Api api;

  @override
  State<OpenTroubles> createState() => _OpenTroublesState();
}

class _OpenTroublesState extends State<OpenTroubles>
    with KeepsFresh<OpenTroubles> {
  List<ServerAlert> _open = const [];

  @override
  void initState() {
    super.initState();
    unawaited(look());
  }

  @override
  Future<void> look() async {
    try {
      final data = await widget.api.get(Operation.serverAlerts);
      final open = [
        ...ServerAlert.all(data),
        ...ServerAlert.setAside(data),
      ].where((alert) => alert.troubling).toList();
      if (mounted) setState(() => _open = open);
    } on Object catch (_) {}
  }

  @override
  Widget build(BuildContext context) {
    if (_open.isEmpty) return const SizedBox.shrink();
    final w = context.words;
    return SettingsGroup(title: w.serverOpenNow, [
      for (final alert in _open)
        SettingsLine(
          matterSaid(w, AlertMatter(alert), const []).title,
          detail: switch (dateAt(context, alert.since)) {
            final since? => w.careSince(w.midway(since)),
            null => null,
          },
          leading: LiveTile(matterPlace(AlertMatter(alert))),
        ),
    ]);
  }
}
