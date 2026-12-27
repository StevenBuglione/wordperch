import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/admin_door.dart';
import '../../data/api.dart';
import '../../ui/adaptive.dart';
import '../lock/scope.dart';
import 'approval_prompt.dart';

class ApprovalWatch extends StatefulWidget {
  const ApprovalWatch(
    this.api, {
    required this.me,
    required this.child,
    super.key,
  });
  final Api api;
  final String me;
  final Widget child;
  @override
  State<ApprovalWatch> createState() => _ApprovalWatch();
}

class _ApprovalWatch extends State<ApprovalWatch> with WidgetsBindingObserver {
  static const _every = Duration(seconds: 20);
  late final door = AdminDoor(widget.api);
  late final _lock = AppLockScope.of(context);
  final _seen = <String>{};
  Timer? _next;
  bool _asking = false, _foreground = true;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    WidgetsBinding.instance.addPostFrameCallback((_) => unawaited(check()));
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _next?.cancel();
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    _foreground = state == AppLifecycleState.resumed;
    _next?.cancel();
    if (_foreground) unawaited(check());
  }

  Future<void> check() async {
    _next?.cancel();
    if (!mounted || _asking || !displayOf(context).mobile) return;
    try {
      await _lock?.whenOpen();
      final waiting = await door.requests();
      if (waiting == null || !mounted || !_foreground) return;
      final asking = waiting.where((r) => !_seen.contains(r.id)).firstOrNull;
      if (asking != null && !_asking) {
        _asking = true;
        await _lock?.whenOpen();
        if (!mounted) return;
        _seen.add(asking.id);
        await askIsThisYou(context, door, asking, me: widget.me);
        _asking = false;
      }
    } on Object catch (_) {
      _asking = false;
    }
    if (!mounted || !_foreground) return;
    _next?.cancel();
    _next = Timer(_every, () => unawaited(check()));
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
