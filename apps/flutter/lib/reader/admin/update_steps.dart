import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/server_updates.dart';
import '../../domain/server_updates.dart';
import '../../ui/readable_text.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'common.dart';

class UpdateSteps extends StatefulWidget {
  const UpdateSteps(this.api, {super.key});
  final Api api;

  @override
  State<UpdateSteps> createState() => _UpdateStepsState();
}

class _UpdateStepsState extends State<UpdateSteps> {
  ServerUpdate? _update;

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  Future<void> _look() async {
    try {
      final found = await readServerUpdate(widget.api);
      if (mounted) setState(() => _update = found);
    } on Object catch (_) {}
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final update = _update;
    final latest = update?.latest;
    if (update == null || latest == null || update.managed) {
      return const SizedBox.shrink();
    }
    final command = update.install.command;
    return PhoneGroup(
      [
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              text(switch (update.install) {
                ServerInstall.container => w.updateHowContainer,
                ServerInstall.nix => w.updateHowNix(latest),
                ServerInstall.other ||
                ServerInstall.managed => w.updateHowOther(latest),
              }, PhoneType.detail),
              if (command != null) ...[
                gap(12),
                ReadableText(
                  command,
                  style: const TextStyle(fontFamily: 'monospace'),
                ),
              ],
            ],
          ),
        ),
      ],
      title: w.updateHow,
      footer: w.updateBackupFirst,
    );
  }
}
