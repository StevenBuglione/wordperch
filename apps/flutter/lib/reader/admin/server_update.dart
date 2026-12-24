import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/server_updates.dart';
import '../i18n/language.dart';
import '../settings/fresh.dart';
import '../settings/phone_rows.dart';
import 'common.dart';
import 'place.dart';

class ServerUpdateRow extends StatefulWidget {
  const ServerUpdateRow(this.api, this.open, {super.key});
  final Api api;
  final VoidCallback open;

  @override
  State<ServerUpdateRow> createState() => _ServerUpdateRowState();
}

class _ServerUpdateRowState extends State<ServerUpdateRow>
    with KeepsFresh<ServerUpdateRow> {
  ServerUpdate? _update;

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  @override
  Future<void> look() => _look();

  Future<void> _look() async {
    try {
      final data = await widget.api.get(Operation.serverUpdate);
      if (mounted) setState(() => _update = ServerUpdate.from(data));
    } on Object catch (_) {}
  }

  String? _value(ReaderStrings w) => switch (_update) {
    null => null,
    ServerUpdate(changing: true) => w.updatesRunning,
    ServerUpdate(:final latest?) => w.updateAvailable(latest),
    ServerUpdate(checks: false) => w.updateOff,
    ServerUpdate(checkedAt: null, :final current) => current,
    _ => w.updateNone,
  };

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return PhoneRow(
      w.adminUpdates,
      leading: PreferenceIcon('updates', OwnerPlace.updates.icon),
      value: _value(w),
      valueColor: _update?.latest == null ? null : Tones.of(context).accent,
      onTap: widget.open,
    );
  }
}
