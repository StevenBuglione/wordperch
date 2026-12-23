import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'common.dart';
import 'place.dart';
import 'server_alerts.dart';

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
  Json? progress;
  bool looked = false, busy = false;
  int turn = 0;

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  @override
  void didUpdateWidget(ServerStatus old) {
    super.didUpdateWidget(old);
    if (old.overview != widget.overview) unawaited(_look());
  }

  Future<void> _look() async {
    final mine = ++turn;
    Json? found;
    try {
      found = await widget.api.get(Operation.setupProgress);
    } on Object catch (_) {}
    if (!mounted || mine != turn) return;
    setState(() {
      progress = found;
      looked = true;
    });
  }

  Future<void> _done() async {
    setState(() => busy = true);
    try {
      await widget.api.call(Operation.changeSetup, body: {'action': 'dismiss'});
      await _look();
    } on Object catch (error) {
      if (mounted) toast(context, humanError(error));
    }
    if (mounted) setState(() => busy = false);
  }

  Widget _need(String title, {String? detail, VoidCallback? onTap}) => PhoneRow(
    title,
    subtitle: detail,
    leading: WpGlyph(
      Icons.error_outline,
      size: 28,
      color: Tones.of(context).isDark
          ? const Color(0xffff9f0a)
          : const Color(0xffb25000),
    ),
    onTap: onTap,
  );

  List<Widget> _rows(ServerNeed need) {
    final w = context.words;
    return switch (need) {
      ServerNeed.setup => [
        _need(
          w.serverFinishSetup,
          detail: [
            for (final part in setupLeft(progress))
              switch (part) {
                SetupPart.owner => w.setupBecomeOwner,
                SetupPart.books => w.setupPhoneBooks,
                SetupPart.ai => w.setupPhoneAi,
                SetupPart.people => w.setupPhonePeople,
              },
          ].join(', '),
          onTap: widget.setUp,
        ),
        SettingsItem(
          w.clientIMDone,
          action: SettingAction.perform,
          onTap: busy ? null : _done,
        ),
      ],
      ServerNeed.library => [
        _need(
          w.clientConnectYourFirstLibrary,
          onTap: () => widget.open(OwnerPlace.libraries),
        ),
      ],
      ServerNeed.people => [
        _need(
          w.clientInviteYourFirstReader,
          onTap: () => widget.open(OwnerPlace.readers),
        ),
      ],
    };
  }

  Widget _calm(AlertCheck check) {
    final w = context.words;
    return PhoneGroup([
      switch (check) {
        AlertCheck.looking => PhoneRow(w.adminChecking),
        AlertCheck.failed => _need(w.serverUnchecked),
        AlertCheck.clear when !looked => PhoneRow(w.adminChecking),
        AlertCheck.clear => PhoneRow(
          w.serverRunning,
          leading: WpGlyph(
            Icons.check_circle,
            size: 28,
            color: Tones.of(context).isDark
                ? const Color(0xff30d158)
                : const Color(0xff248a3d),
          ),
        ),
      },
    ]);
  }

  @override
  Widget build(BuildContext context) {
    final needs = serverNeeds(widget.overview, progress);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        ServerAlerts(
          widget.api,
          open: widget.open,
          calm: (check) => needs.isEmpty || check == AlertCheck.failed
              ? _calm(check)
              : const SizedBox.shrink(),
        ),
        if (needs.isNotEmpty)
          PhoneGroup([for (final need in needs) ..._rows(need)]),
      ],
    );
  }
}
