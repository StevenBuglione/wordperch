import 'package:material_ui/material_ui.dart';

import '../../domain/server_updates.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'common.dart';
import 'update_words.dart';

class UpdateProgress extends StatelessWidget {
  const UpdateProgress(
    this.change, {
    required this.away,
    required this.late,
    super.key,
  });
  final ServerChange change;
  final bool away, late;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Padding(
      padding: const EdgeInsets.fromLTRB(12, 48, 12, 24),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Semantics(
            container: true,
            liveRegion: true,
            child: Column(
              children: [
                text(
                  late ? w.updatesLate : changeTitle(w, change),
                  23,
                  bold: true,
                  align: TextAlign.center,
                  phone: PhoneText.heading,
                ),
                gap(10),
                text(
                  late
                      ? w.updatesLateNote
                      : changeNote(
                          w,
                          away ? ChangeState.restarting : change.state,
                        ),
                  PhoneType.row,
                  color: muted,
                  tracking: -.12,
                  height: 1.35,
                  align: TextAlign.center,
                ),
              ],
            ),
          ),
          gap(26),
          ClipRRect(
            borderRadius: BorderRadius.circular(3),
            child: LinearProgressIndicator(
              value: change.percent.clamp(0, 100) / 100,
              minHeight: 6,
              semanticsLabel: w.adminUpdates,
            ),
          ),
          gap(22),
          text(
            w.updatesLeave,
            PhoneType.heading,
            color: muted,
            tracking: -.1,
            align: TextAlign.center,
          ),
        ],
      ),
    );
  }
}
