import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'package:flutter/material.dart';
import '../../kit.dart';
import '../../presets.dart';
import 'manuscript.dart';
import 'paper.dart';
import 'accessible_page.dart';
import 'reading_blocks.dart';
import 'editor_codec.dart';

class ManuscriptView extends StatelessWidget {
  const ManuscriptView(
    this.buffer,
    this.d,
    this.scroll,
    this.open, {
    super.key,
    this.focus,
    this.large = false,
    this.header,
    this.plainHint,
    this.autoFocus = false,
    this.footer,
    this.editable = true,
  });
  final Manuscript buffer;
  final Display d;
  final af.EditorScrollController scroll;
  final ValueChanged<String> open;
  final FocusNode? focus;
  final bool large, editable;
  final Widget? header, footer;

  /// The shipping annotation format stores literal text. Only Playground
  /// documents can persist rich nodes and Markdown conversions.
  final String? plainHint;
  final bool autoFocus;
  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final styles = af.TextStyleConfiguration(
      text: type(large ? 24 : 19, color: tones.ink),
      lineHeight: 1.48,
      href: type(18, color: tones.accent),
      code: type(17, color: tones.accent),
    );
    const highlight = Color(0x63c2812d);
    final style = d.mobile
        ? af.EditorStyle.mobile(
            padding: EdgeInsets.zero,
            textStyleConfiguration: styles,
            cursorColor: tones.accent,
            selectionColor: highlight,
            dragHandleColor: tones.accent,
          )
        : af.EditorStyle.desktop(
            padding: EdgeInsets.zero,
            textStyleConfiguration: styles,
            cursorColor: tones.accent,
            selectionColor: highlight,
          );
    final paragraph = af.BlockComponentConfiguration(
      padding: (_) => const EdgeInsets.symmetric(vertical: 7),
      placeholderText: (_) => plainHint ?? 'Write a thought…',
      textStyle: (node, {TextSpan? textSpan}) => styles.text,
    );
    return af.AppFlowyEditor(
      editorState: buffer.state,
      autoFocus: autoFocus,
      characterShortcutEvents: plainHint == null ? null : [af.insertNewLine],
      commandShortcutEvents: plainHint == null ? null : _textCommands,
      editorStyle: style,
      focusNode: focus,
      editorScrollController: scroll,
      blockComponentBuilders: {
        ...af.standardBlockComponentBuilderMap,
        if (plainHint == null) af.PageBlockKeys.type: AccessiblePageBuilder(),
        af.ParagraphBlockKeys.type: af.ParagraphBlockComponentBuilder(
          configuration: paragraph,
          // Empty notebooks show the writing cue before focus. Plain-text
          // annotations keep the default selection-driven hint.
          showPlaceholder: plainHint != null
              ? null
              : (editor, node) {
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
            placeholderText: (_) => 'Heading',
            padding: (_) => const EdgeInsets.only(top: 19, bottom: 7),
          ),
        ),
        for (final kind in BlockKind.values.where((k) => k.custom))
          component(kind): ReadingBlockBuilder(buffer, open),
      },
      editable: editable,
      header: header,
      footer: footer,
    );
  }
}

// Formatting shortcuts would silently remove literal characters when the
// note is projected to the plain-text server format.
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
  af.exitEditingCommand,
  af.pageUpCommand,
  af.pageDownCommand,
  af.selectAllCommand,
  af.copyCommand,
  ...af.pasteCommands,
  af.cutCommand,
];
