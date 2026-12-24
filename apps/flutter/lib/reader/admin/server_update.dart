import 'package:material_ui/material_ui.dart';

import '../../domain/server_updates.dart';
import '../i18n/language.dart';
import '../server/director.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import 'common.dart';

class ServerUpdateRow extends StatelessWidget {
  const ServerUpdateRow(this.update, this.open, {this.clock, super.key});
  final ServerUpdate? update;
  final VoidCallback open;
  final HomeDirector? clock;

  String? _value(ReaderStrings w) => switch (update) {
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
    final waits = update?.latest != null && !update!.changing;
    return SettingsLine(
      w.adminUpdates,
      badge: waits ? 1 : 0,
      leading: LiveTile(
        ServerPlace.updates,
        clock: clock,
        mark: waits ? TileMark.letter : TileMark.none,
      ),
      value: _value(w),
      open: open,
    );
  }
}
