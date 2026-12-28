import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/hint_ink.dart';
import '../../../ui/reader_sheet.dart';
import '../../../ui/whole_label.dart';
import '../../../ui/worded_end.dart';
import '../../../ui/wp_glyph.dart';

Future<T?> showNotesSheet<T>(
  BuildContext context,
  Widget Function(BuildContext context) builder,
) => showReaderSheet<T>(
  context: context,
  rounded: true,
  backgroundColor: Tones.of(context).raised,
  builder: builder,
);

class NotesSheet extends StatelessWidget {
  const NotesSheet({
    required this.title,
    required this.slivers,
    this.done,
    this.doneLabel,
    this.top,
    super.key,
  });
  final String title;
  final List<Widget> slivers;
  final VoidCallback? done;
  final String? doneLabel;
  final Widget? top;

  @override
  Widget build(BuildContext context) {
    final keys = MediaQuery.viewInsetsOf(context).bottom;
    final height = MediaQuery.sizeOf(context).height;
    return SizedBox(
      height: keys > 0 && height < 520
          ? height
          : math.min(height * .84, height - 80),
      child: Column(
        children: [
          const Padding(
            padding: EdgeInsets.only(bottom: 8),
            child: SheetGrip(),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(UiEdge.page, 0, 12, 10),
            child: Row(
              children: [
                Expanded(
                  child: Semantics(
                    header: true,
                    child: text(
                      title,
                      22,
                      weight: FontWeight.w700,
                      tracking: -.6,
                    ),
                  ),
                ),
                if (done != null)
                  TextButton(
                    style: TextButton.styleFrom(
                      minimumSize: const Size(60, 44),
                    ),
                    onPressed: done,
                    child: text(
                      doneLabel ?? '',
                      17,
                      weight: FontWeight.w600,
                      color: Tones.of(context).accent,
                    ),
                  ),
              ],
            ),
          ),
          ?top,
          Expanded(
            child: Padding(
              padding: EdgeInsets.only(bottom: keys),
              child: CustomScrollView(
                keyboardDismissBehavior:
                    ScrollViewKeyboardDismissBehavior.onDrag,
                slivers: [
                  ...slivers,
                  SliverToBoxAdapter(
                    child: SizedBox(
                      height:
                          math.max(
                            0,
                            MediaQuery.paddingOf(context).bottom - keys,
                          ) +
                          28,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class SheetField extends StatelessWidget {
  const SheetField(
    this.controller, {
    this.label,
    this.hint,
    this.focus,
    this.changed,
    this.search = false,
    this.first = false,
    this.most = 2000,
    super.key,
  });
  final TextEditingController controller;
  final String? label, hint;
  final FocusNode? focus;
  final ValueChanged<String>? changed;
  final bool search, first;
  final int most;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final faint = type(17, height: 1.35, color: hintInk(context));
    final (plain, whole) = hint == null
        ? (null, null)
        : WholeLabel.of(context, hint!, faint);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (label case final label?)
          Padding(
            padding: const EdgeInsets.fromLTRB(4, 0, 4, 6),
            child: ExcludeSemantics(
              child: text(label, 15, color: tone.coverCaption),
            ),
          ),
        DecoratedBox(
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(
              search ? UiCorner.group : UiCorner.card,
            ),
            color: tone.ink.withValues(alpha: tone == Tones.paper ? .07 : .09),
          ),
          child: Padding(
            padding: EdgeInsets.only(left: search ? 14 : 0),
            child: Row(
              children: [
                if (search) ...[
                  WpGlyph(Icons.search, size: 20, color: tone.secondary),
                  gap(10),
                ],
                Expanded(
                  child: Semantics(
                    label: label,
                    child: TextField(
                      controller: controller,
                      focusNode: focus,
                      autofocus: first,
                      onChanged: changed,
                      maxLines: !search
                          ? null
                          : stacksRows(context)
                          ? 3
                          : 1,
                      keyboardType: search ? TextInputType.text : null,
                      maxLength: most,
                      buildCounter:
                          (
                            _, {
                            required currentLength,
                            required isFocused,
                            required maxLength,
                          }) => null,
                      textCapitalization: search
                          ? TextCapitalization.none
                          : TextCapitalization.sentences,
                      autocorrect: !search,
                      cursorColor: tone.accent,
                      style: type(17, height: 1.35, color: tone.ink),
                      decoration:
                          InputDecoration.collapsed(
                            hintText: search ? plain : hint,
                            hintStyle: faint,
                          ).copyWith(
                            hint: search ? whole : null,
                            contentPadding: EdgeInsets.fromLTRB(
                              search ? 0 : 14,
                              12,
                              14,
                              12,
                            ),
                          ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}
