import 'dart:async';

import 'package:flutter/widgets.dart';

import '../data/admin_door.dart';
import '../data/api.dart';
import '../data/catalog.dart';
import 'admin/new_account.dart';
import 'session_host.dart';

Future<bool> finishAccount(
  BuildContext context,
  Api api,
  ReaderIdentity reader,
) async {
  final door = AdminDoor(api);
  var appointed = false;
  try {
    final held = await door.access();
    appointed = held != null && !held.linked && held.appointedUntil != null;
  } on Object catch (_) {}
  if (!context.mounted) return false;
  final result = await openNewAccount(
    context,
    door,
    reader.name,
    reason: appointed ? NewAccountReason.appointed : NewAccountReason.reader,
  );
  return result == NewAccountResult.made;
}

class FinishAccountOnOpening extends StatefulWidget {
  const FinishAccountOnOpening(
    this.api,
    this.reader, {
    required this.first,
    required this.child,
    super.key,
  });
  final Api api;
  final ReaderIdentity reader;
  final bool Function() first;
  final Widget child;
  @override
  State<FinishAccountOnOpening> createState() => _FinishAccountOnOpeningState();
}

class _FinishAccountOnOpeningState extends State<FinishAccountOnOpening> {
  @override
  void initState() {
    super.initState();
    if (!widget.reader.finishAccount || !widget.first()) return;
    WidgetsBinding.instance.addPostFrameCallback((_) => unawaited(ask()));
  }

  Future<void> ask() async {
    if (!mounted) return;
    final made = await finishAccount(context, widget.api, widget.reader);
    if (made && mounted) SessionHost.finish(context);
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
