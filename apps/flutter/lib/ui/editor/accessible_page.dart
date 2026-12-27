import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'package:flutter/widgets.dart';

class AccessiblePageBuilder extends af.PageBlockComponentBuilder {
  AccessiblePageBuilder(this.label);
  final String label;

  @override
  af.BlockComponentWidget build(
    af.BlockComponentContext blockComponentContext,
  ) => _NotePage(blockComponentContext, label);
}

class _NotePage extends af.PageBlockComponent {
  _NotePage(af.BlockComponentContext context, this.label)
    : super(
        key: context.node.key,
        node: context.node,
        header: context.header,
        footer: context.footer,
        wrapper: context.wrapper,
      );
  final String label;

  @override
  Widget build(BuildContext context) =>
      Semantics(label: label, child: super.build(context));
}
