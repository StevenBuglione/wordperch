import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'package:flutter/widgets.dart';

/// The page is inside AppFlowy's gesture and focus services. A label outside
/// the editor's overlay would leave the actual tap target unnamed.
class AccessiblePageBuilder extends af.PageBlockComponentBuilder {
  @override
  af.BlockComponentWidget build(
    af.BlockComponentContext blockComponentContext,
  ) => _NotePage(blockComponentContext);
}

class _NotePage extends af.PageBlockComponent {
  _NotePage(af.BlockComponentContext context)
    : super(
        key: context.node.key,
        node: context.node,
        header: context.header,
        footer: context.footer,
        wrapper: context.wrapper,
      );

  @override
  Widget build(BuildContext context) =>
      Semantics(label: 'Note editor', child: super.build(context));
}
