import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../ui/leave_page.dart';
import 'notes/writing.dart';

class KeepsDraft extends StatefulWidget {
  const KeepsDraft(
    this.fields, {
    required this.child,
    this.busy = false,
    this.before,
    super.key,
  });
  final List<TextEditingController> fields;
  final bool busy;
  final List<String>? before;
  final Widget child;

  @override
  State<KeepsDraft> createState() => _KeepsDraft();
}

class _KeepsDraft extends State<KeepsDraft> {
  late final _before =
      widget.before ?? [for (final field in widget.fields) field.text];
  late final _typed = Listenable.merge(widget.fields);
  bool _asking = false;

  @override
  void initState() {
    super.initState();
    _before;
  }

  bool get _changed {
    for (final (i, field) in widget.fields.indexed) {
      if (field.text.trim() != _before[i].trim()) return true;
    }
    return false;
  }

  Future<void> _ask() async {
    if (_asking || widget.busy) return;
    _asking = true;
    final leaves = await writingDecision(
      context,
      title: (words) => words.commonDiscardChanges,
      accept: (words) => words.commonDiscard,
      cancel: (words) => words.settingsKeepWriting,
      destructive: true,
    );
    _asking = false;
    if (leaves && mounted) leavePage(context);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: _typed,
    child: widget.child,
    builder: (context, child) => PopScope<Object?>(
      canPop: !widget.busy && !_changed,
      onPopInvokedWithResult: (left, _) {
        if (!left) unawaited(_ask());
      },
      child: child!,
    ),
  );
}
