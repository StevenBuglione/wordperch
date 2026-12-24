import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../ui/glass_menu.dart';
import '../../ui/hold_menu.dart';
import '../../ui/lifted_menu.dart';
import '../i18n/language.dart';

class StopHold extends StatelessWidget {
  const StopHold(
    this.label,
    this.stop, {
    required this.ground,
    required this.lifted,
    required this.child,
    super.key,
  });
  final String label;
  final VoidCallback? stop;
  final Color ground;
  final WidgetBuilder lifted;
  final Widget child;

  Future<void> _menu(BuildContext context, VoidCallback stop) async {
    final chosen = await showLiftedMenu<VoidCallback>(
      context,
      dismiss: context.words.commonClose,
      lifted: lifted(context),
      ground: ground,
      room: EdgeInsets.zero,
      items: [GlassMenuItem(stop, label, Icons.close)],
    );
    chosen?.call();
  }

  @override
  Widget build(BuildContext context) => HoldMenu(
    open: switch (stop) {
      final stop? => () => unawaited(_menu(context, stop)),
      null => null,
    },
    child: child,
  );
}
