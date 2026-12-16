import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'package:flutter/material.dart';
import '../../kit.dart';
import '../../presets.dart';
import 'manuscript.dart';
import 'paper.dart';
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
      placeholderText: (_) => 'Write a thought…',
      textStyle: (node, {TextSpan? textSpan}) => styles.text,
    );
    return af.AppFlowyEditor(
      editorState: buffer.state,
      editorStyle: style,
      focusNode: focus,
      editorScrollController: scroll,
      blockComponentBuilders: {
        ...af.standardBlockComponentBuilderMap,
        af.ParagraphBlockKeys.type: af.ParagraphBlockComponentBuilder(
          configuration: paragraph,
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
