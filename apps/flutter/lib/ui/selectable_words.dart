import 'package:material_ui/material_ui.dart';

class SelectableWords extends StatefulWidget {
  const SelectableWords({
    required this.child,
    required this.askLabel,
    required this.ask,
    super.key,
  });
  final Widget child;
  final String askLabel;
  final ValueChanged<String> ask;

  @override
  State<SelectableWords> createState() => _SelectableWordsState();
}

class _SelectableWordsState extends State<SelectableWords> {
  final _passedByTab = FocusNode(
    debugLabel: 'SelectableWords',
    skipTraversal: true,
  );
  var _picked = '';

  @override
  void dispose() {
    _passedByTab.dispose();
    super.dispose();
  }

  void _ask(SelectableRegionState region) {
    final picked = _picked;
    ContextMenuController.removeAny();
    region.clearSelection();
    widget.ask(picked);
  }

  @override
  Widget build(BuildContext context) => SelectionArea(
    focusNode: _passedByTab,
    onSelectionChanged: (value) => _picked = value?.plainText ?? '',
    contextMenuBuilder: (context, region) =>
        AdaptiveTextSelectionToolbar.buttonItems(
          anchors: region.contextMenuAnchors,
          buttonItems: [
            ContextMenuButtonItem(
              label: widget.askLabel,
              onPressed: () => _ask(region),
            ),
            ...region.contextMenuButtonItems,
          ],
        ),
    child: widget.child,
  );
}
