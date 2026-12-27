import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../presets.dart';
import '../hint_ink.dart';
import 'accessible_page.dart';
import 'manuscript.dart';

class ManuscriptView extends StatelessWidget {
  const ManuscriptView(
    this.buffer,
    this.d,
    this.scroll, {
    this.blocks = const {},
    super.key,
    this.focus,
    this.large = false,
    this.header,
    this.plainHint,
    this.emptyHint = '',
    this.headingHint = '',
    this.label = '',
    this.autoFocus = false,
    this.footer,
    this.editable = true,
  });
  final Manuscript buffer;
  final Display d;
  final af.EditorScrollController scroll;
  final Map<String, af.BlockComponentBuilder> blocks;
  final FocusNode? focus;
  final bool large, editable;
  final Widget? header, footer;

  final String? plainHint;
  final String emptyHint, headingHint, label;
  final bool autoFocus;
  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final writing = d.mobile && !d.short && plainHint != null && !large;
    final styles = af.TextStyleConfiguration(
      text: type(
        large
            ? 24
            : writing
            ? 17
            : 19,
        color: tones.ink,
      ),
      lineHeight: writing ? 1.36 : 1.48,
      href: type(18, color: tones.accent),
      code: type(17, color: tones.accent),
    );
    const highlight = Color(0x63c2812d);
    final style = d.mobile
        ? af.EditorStyle.mobile(
            textScaleFactor: writing
                ? MediaQuery.textScalerOf(context).scale(17) / 17
                : 1,
            padding: EdgeInsets.zero,
            textStyleConfiguration: styles,
            cursorColor: tones.accent,
            selectionColor: writing
                ? tones.accent.withValues(alpha: .3)
                : highlight,
            dragHandleColor: tones.accent,
          )
        : af.EditorStyle.desktop(
            padding: EdgeInsets.zero,
            textStyleConfiguration: styles,
            cursorColor: tones.accent,
            selectionColor: highlight,
          );
    buffer.hint = plainHint;
    final quiet = hintInk(context);
    final paragraph = af.BlockComponentConfiguration(
      padding: (_) => EdgeInsets.symmetric(vertical: writing ? 1 : 7),
      placeholderText: (_) => buffer.hint ?? emptyHint,
      placeholderTextStyle: (node, {TextSpan? textSpan}) =>
          TextStyle(color: quiet),
      textStyle: (node, {TextSpan? textSpan}) => styles.text,
    );
    return FocusTraversalGroup(
      policy: _WordsLast(focus),
      child: af.AppFlowyEditor(
        editorState: buffer.state,
        autoFocus: autoFocus,
        characterShortcutEvents: plainHint == null ? null : [af.insertNewLine],
        commandShortcutEvents: plainHint == null ? null : _textCommands,
        editorStyle: style,
        focusNode: focus,
        editorScrollController: scroll,
        blockComponentBuilders: {
          ...af.standardBlockComponentBuilderMap,
          if (plainHint == null)
            af.PageBlockKeys.type: AccessiblePageBuilder(label),
          af.ParagraphBlockKeys.type: af.ParagraphBlockComponentBuilder(
            configuration: paragraph,
            showPlaceholder: (editor, node) {
              if (editor.document.root.children.length == 1) return true;
              final selection = editor.selection;
              return selection != null &&
                  selection.isSingle &&
                  editor.getNodeAtPath(selection.start.path) == node;
            },
          ),
          af.HeadingBlockKeys.type: af.HeadingBlockComponentBuilder(
            configuration: af.BlockComponentConfiguration(
              textStyle: (node, {TextSpan? textSpan}) => type(25, book: true),
              placeholderText: (_) => headingHint,
              padding: (_) => const EdgeInsets.only(top: 19, bottom: 7),
            ),
          ),
          ...blocks,
        },
        editable: editable,
        header: _OpenToTab(child: header ?? const SizedBox.shrink()),
        footer: footer,
      ),
    );
  }
}

class _WordsLast extends ReadingOrderTraversalPolicy {
  _WordsLast(this.words);
  final FocusNode? words;

  @override
  Iterable<FocusNode> sortDescendants(
    Iterable<FocusNode> descendants,
    FocusNode currentNode,
  ) {
    final sorted = super.sortDescendants(descendants, currentNode).toList();
    return [
      for (final node in sorted)
        if (node != words) node,
      if (sorted.contains(words)) words!,
    ];
  }
}

class _OpenToTab extends StatelessWidget {
  const _OpenToTab({required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    FocusScope.of(context).traversalEdgeBehavior =
        TraversalEdgeBehavior.parentScope;
    return child;
  }
}

final _textCommands = [
  af.undoCommand,
  af.redoCommand,
  af.backspaceCommand,
  af.deleteLeftWordCommand,
  af.deleteLeftSentenceCommand,
  af.deleteCommand,
  af.deleteRightWordCommand,
  ...af.arrowLeftKeys,
  ...af.arrowRightKeys,
  ...af.arrowUpKeys,
  ...af.arrowDownKeys,
  af.homeCommand,
  af.endCommand,
  af.pageUpCommand,
  af.pageDownCommand,
  af.selectAllCommand,
  af.copyCommand,
  ...af.pasteCommands,
  af.cutCommand,
];
