import 'package:flutter/rendering.dart' show SelectedContent;
import 'package:material_ui/material_ui.dart';

class SelectableWords extends StatefulWidget {
  const SelectableWords({
    required this.child,
    this.onSelectionChanged,
    this.contextMenuBuilder,
    super.key,
  });
  final Widget child;
  final ValueChanged<SelectedContent?>? onSelectionChanged;
  final SelectableRegionContextMenuBuilder? contextMenuBuilder;

  @override
  State<SelectableWords> createState() => _SelectableWordsState();
}

class _SelectableWordsState extends State<SelectableWords> {
  final _passedByTab = FocusNode(
    debugLabel: 'SelectableWords',
    skipTraversal: true,
  );

  @override
  void dispose() {
    _passedByTab.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => SelectionArea(
    focusNode: _passedByTab,
    onSelectionChanged: widget.onSelectionChanged,
    contextMenuBuilder: widget.contextMenuBuilder,
    child: widget.child,
  );
}
