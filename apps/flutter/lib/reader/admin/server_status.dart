import 'package:material_ui/material_ui.dart';

import '../../data/setup.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'common.dart';
import 'place.dart';

class ServerStatus extends StatefulWidget {
  const ServerStatus(
    this.api,
    this.overview, {
    required this.open,
    required this.setUp,
    super.key,
  });
  final Api api;
  final Json overview;
  final ValueChanged<OwnerPlace> open;
  final VoidCallback setUp;
  @override
  State<ServerStatus> createState() => _ServerStatusState();
}

class _ServerStatusState extends State<ServerStatus> {
  late final facts = (_left(), _away()).wait;

  Future<List<String>> _left() async {
    try {
      final data = await widget.api.get(Operation.setupProgress);
      if (data['dismissed'] == true || data['finished'] == true) return [];
      return items(data, 'steps')
          .where((step) => step['state'] != 'done')
          .map((step) => setupSteps[step['id']])
          .nonNulls
          .toList();
    } on Object catch (_) {
      return [];
    }
  }

  Future<List<String>?> _away() async {
    try {
      return librariesAway(await widget.api.get(Operation.adminLibraries));
    } on Object catch (_) {
      return null;
    }
  }

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: facts,
    builder: (context, found) {
      final w = context.words;
      final (steps, away) = found.data ?? (const <String>[], null);
      final overview = widget.overview;
      final waiting = overview['pluginsWaiting'] as int? ?? 0;
      final dark = Tones.of(context).isDark;
      Widget alert(String title, {String? detail, VoidCallback? onTap}) =>
          PhoneRow(
            title,
            subtitle: detail,
            leading: WpGlyph(
              Icons.error_outline,
              size: 28,
              color: dark ? const Color(0xffff9f0a) : const Color(0xffb25000),
            ),
            onTap: onTap,
          );
      final rows = [
        for (final kind in serverAlerts(
          overview,
          setupLeft: steps.isNotEmpty,
          away: away ?? const [],
        ))
          switch (kind) {
            ServerAlert.setup => alert(
              w.serverFinishSetup,
              detail: steps.join(', '),
              onTap: widget.setUp,
            ),
            ServerAlert.library => alert(
              w.clientConnectYourFirstLibrary,
              onTap: () => widget.open(OwnerPlace.libraries),
            ),
            ServerAlert.away => alert(
              w.serverLibraryAway,
              detail: away?.join(', '),
              onTap: () => widget.open(OwnerPlace.libraries),
            ),
            ServerAlert.disk => alert(w.clientStorageIsNearlyFullCheckTheDisk),
            ServerAlert.plugins => alert(
              w.adminAttentionPluginsWaiting(waiting, waiting),
              onTap: () => widget.open(OwnerPlace.plugins),
            ),
            ServerAlert.people => alert(
              w.clientInviteYourFirstReader,
              onTap: () => widget.open(OwnerPlace.readers),
            ),
          },
      ];
      return PhoneGroup(
        rows.isNotEmpty
            ? rows
            : !found.hasData
            ? [PhoneRow(w.adminChecking)]
            : away == null
            ? [alert(w.accessLibraryError)]
            : [
                PhoneRow(
                  w.serverRunning,
                  leading: WpGlyph(
                    Icons.check_circle,
                    size: 28,
                    color: dark
                        ? const Color(0xff30d158)
                        : const Color(0xff248a3d),
                  ),
                ),
              ],
      );
    },
  );
}
