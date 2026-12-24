import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/server_care.dart';
import '../i18n/language.dart';
import '../server/director.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import '../settings/fresh.dart';
import '../settings/phone_rows.dart';
import 'agent_downloads.dart';
import 'common.dart';
import 'place.dart';

Future<void> showServerUpdate(BuildContext context, ServerUpdate update) =>
    showPanel<void>(context, ServerUpdateDetails(update));

class ServerUpdateRow extends StatefulWidget {
  const ServerUpdateRow(this.api, {this.clock, super.key});
  final Api api;
  final HomeDirector? clock;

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

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final update = _update;
    final newer = update?.latest != null;
    return SettingsLine(
      w.adminUpdates,
      badge: newer ? 1 : 0,
      leading: LiveTile(
        ServerPlace.updates,
        clock: widget.clock,
        mark: newer ? TileMark.letter : TileMark.none,
      ),
      value: update == null
          ? null
          : update.latest != null
          ? w.updateAvailable(update.latest)
          : !update.checks
          ? w.updateOff
          : update.checkedAt == null
          ? update.current
          : w.updateNone,
      open: update == null ? null : () => showServerUpdate(context, update),
    );
  }
}

class ServerUpdateDetails extends StatelessWidget {
  const ServerUpdateDetails(this.update, {super.key});
  final ServerUpdate update;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final latest = update.latest;
    final checked = dateAt(context, update.checkedAt);
    final notes = update.notes;
    final phone = displayOf(context).mobile;
    final steps = [
      if (phone) OwnerPlace.advanced.title(w),
      OwnerPlace.settings.title(w, phone: phone),
    ].join(' › ');
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: text(
            latest == null ? w.updateTitle : w.careUpdate(latest),
            23,
            bold: true,
            phone: PhoneText.heading,
          ),
        ),
        gap(18),
        PhoneGroup(
          [
            PhoneRow(w.updateCurrent, value: update.current),
            if (latest != null) PhoneRow(w.updateLatest, value: latest),
            if (update.checks && checked != null)
              PhoneRow(w.updateChecked, value: checked),
          ],
          elevated: true,
          footer: latest != null
              ? null
              : update.checks
              ? w.updateUnknown
              : w.updateOffNote,
        ),
        if (latest != null)
          PhoneGroup(
            [
              PhoneRow(w.updateWho, subtitle: w.updateWhere(steps)),
              if (notes != null)
                PhoneRow(
                  w.updateNotes,
                  tint: Tones.of(context).accent,
                  disclosure: false,
                  onTap: () => openTerms(context, notes),
                ),
            ],
            elevated: true,
            footer: w.updateBackupFirst,
          ),
      ],
    );
  }
}
