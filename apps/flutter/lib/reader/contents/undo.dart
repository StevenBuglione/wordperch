import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../ui/glass_notice.dart';
import '../components.dart';
import '../i18n/language.dart';

class UndoDelete {
  UndoDelete() {
    _life = AppLifecycleListener(onHide: settle);
  }
  static const stays = Duration(seconds: 6), staysLong = Duration(seconds: 60);

  late final AppLifecycleListener _life;
  Future<void> Function()? _finish;
  VoidCallback? _hide;
  Timer? _timer;
  final room = ValueNotifier<double>(0);

  void offer(
    BuildContext context,
    String label, {
    required VoidCallback undo,
    required Future<void> Function() finish,
  }) {
    settle();
    final page = Navigator.of(context).context;
    final stay = MediaQuery.accessibleNavigationOf(context) ? staysLong : stays;
    _finish = () async {
      try {
        await finish();
      } on Object catch (e) {
        if (page.mounted) toast(page, humanError(e));
      }
    };
    _timer = Timer(stay, _passed);
    _hide = showGlassNotice(
      context,
      label,
      stay: stay,
      foot: room,
      action: (
        label: context.words.voiceUndo,
        tap: () {
          if (_finish == null) return;
          _forget();
          undo();
        },
      ),
    );
  }

  void _forget() {
    _timer?.cancel();
    _finish = null;
    _hide = null;
  }

  void _passed() {
    final finish = _finish;
    _forget();
    if (finish != null) unawaited(finish());
  }

  void settle() {
    final finish = _finish, hide = _hide;
    if (finish == null) return;
    _forget();
    hide?.call();
    unawaited(finish());
  }

  void dispose() {
    settle();
    _life.dispose();
    room.dispose();
  }
}
