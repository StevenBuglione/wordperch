import 'dart:ui' show BoxHeightStyle;

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../domain/text_anchor.dart';
import 'chapter_surface.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'page_layout.dart';
import 'paragraph_run.dart';
import 'passage_tools.dart';
import 'reading_session.dart';
import 'returning/stop_mark.dart';

Future<void> copyPassage(
  BuildContext context,
  String source,
  ReadRange? picked,
  int from,
  int to,
) async {
  if (picked == null || picked.start < from || picked.end > to) return;
  if (!validOffsets(source, picked.start, picked.end)) return;
  try {
    await Clipboard.setData(
      ClipboardData(text: source.substring(picked.start, picked.end)),
    );
  } on PlatformException {
    if (context.mounted) {
      toast(context, context.words.clientSelectTheTextToCopyIt);
    }
  }
}

class KeptPick extends StatefulWidget {
  const KeptPick(this.selection, {required this.child, super.key});
  final TextSelection? selection;
  final Widget child;

  @override
  State<KeptPick> createState() => _KeptPickState();
}

class _KeptPickState extends State<KeptPick> {
  @override
  void initState() {
    super.initState();
    if (widget.selection != null) _follow();
  }

  @override
  void didUpdateWidget(KeptPick old) {
    super.didUpdateWidget(old);
    if (old.selection != widget.selection) _follow();
  }

  void _follow() {
    WidgetsBinding.instance
      ..addPostFrameCallback((_) => _match())
      ..ensureVisualUpdate();
  }

  void _match() {
    if (!mounted) return;
    final selection = widget.selection;
    void look(Element at) {
      if (at case StatefulElement(state: final EditableTextState field)) {
        final held = field.widget.controller;
        if (selection == null) {
          if (!held.selection.isCollapsed) {
            held.value = TextEditingValue(text: held.text);
          }
        } else if (held.selection.isCollapsed &&
            selection.end <= held.text.length) {
          held.selection = selection;
        }
      } else {
        at.visitChildren(look);
      }
    }

    context.visitChildElements(look);
  }

  @override
  Widget build(BuildContext context) => Focus(
    canRequestFocus: false,
    skipTraversal: true,
    includeSemantics: false,
    onFocusChange: (focused) {
      if (!focused && widget.selection != null) _follow();
    },
    child: widget.child,
  );
}

class PageWriting {
  const PageWriting({
    required this.question,
    required this.ink,
    required this.selecting,
    required this.tapped,
    required this.selected,
    required this.actions,
    required this.copy,
    this.picked,
  });
  final ReadRange? picked;
  final ReadRange? question;
  final Color ink;
  final bool selecting;
  final VoidCallback? tapped;
  final ValueChanged<TextSelection> selected;
  final List<PassageAction> Function(TextSelection selection) actions;
  final Future<void> Function(int from, int to) copy;

  PageWriting elsewhere(VoidCallback adopt) => PageWriting(
    question: null,
    ink: ink,
    selecting: false,
    tapped: tapped,
    selected: (selection) {
      if (selection.isCollapsed) return;
      adopt();
      selected(selection);
    },
    actions: actions,
    copy: copy,
  );
}

class PageText extends StatelessWidget {
  const PageText(
    this.r,
    this.layout, {
    required this.start,
    required this.end,
    this.base = 0,
    this.href,
    this.writing,
    this.named,
    super.key,
  });
  final ReadingSession r;
  final PageLayout layout;
  final int start, end, base;
  final String? href;
  final PageWriting? writing;
  final Map<CustomSemanticsAction, VoidCallback>? named;

  @override
  Widget build(BuildContext context) =>
      switch (r.stopped.within(href ?? r.href)) {
        final stop? when stop >= start && stop < end => StopMark(
          layout,
          start: start,
          end: end,
          stop: stop,
          child: _text(context),
        ),
        _ => _text(context),
      };

  Widget _text(BuildContext context) => SizedBox(
    width: double.infinity,
    child: ClipRect(
      child: Directionality(
        textDirection: layout.direction,
        child: ChapterSurface(
          reader: r,
          layout: layout,
          start: start,
          end: end,
          buildText: (from, to) => _passage(context, from, to),
        ),
      ),
    ),
  );

  Widget _passage(BuildContext context, int from, int to) {
    final visual = layout.run(from, to), held = writing;
    final readable = Semantics(
      container: true,
      customSemanticsActions: named,
      hint: layout.markup?.highlighted(
        from,
        to,
        full: r.look.enabled('detail'),
      ),
      child: _words(context, visual, from, to),
    );
    if (!kIsWeb && !visual.remapped) return readable;
    void copy() => held?.copy(from, to).ignore();
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.keyC, control: true): copy,
        const SingleActivator(LogicalKeyboardKey.keyC, meta: true): copy,
      },
      child: readable,
    );
  }

  TextSpan _span(ParagraphRun visual, int from, int to) {
    final held = writing, question = held?.question;
    if (question == null || question.start >= to || question.end <= from) {
      return visual.span;
    }
    return visual.emphasize(
      (question.start - from).clamp(0, to - from),
      (question.end - from).clamp(0, to - from),
      held!.ink.computeLuminance() > .5
          ? const Color(0xff64b5ff)
          : const Color(0xff0055b6),
    );
  }

  Widget _words(BuildContext context, ParagraphRun visual, int from, int to) {
    final held = writing;
    TextSelection relative(TextSelection s) => !s.isValid
        ? s
        : s.copyWith(
            baseOffset: visual.sourceIndex(s.baseOffset) + from - base,
            extentOffset: visual.sourceIndex(s.extentOffset) + from - base,
          );
    final picked = switch (held?.picked) {
      final range? when from <= range.start && range.end <= to => TextSelection(
        baseOffset: visual.visualIndex(range.start - from),
        extentOffset: visual.visualIndex(range.end - from),
      ),
      _ => null,
    };
    return KeptPick(
      picked,
      key: ValueKey((href ?? r.href, from, to)),
      child: SelectableText.rich(
        _span(visual, from, to),
        scrollPhysics: displayOf(context).mobile && held?.selecting != true
            ? const NeverScrollableScrollPhysics()
            : null,
        semanticsLabel: kIsWeb || visual.remapped
            ? layout.source.substring(from, to)
            : null,
        style: layout.style,
        strutStyle: PageLayout.drawnLines,
        selectionHeightStyle: BoxHeightStyle.max,
        cursorWidth: 0,
        textAlign: layout.alignment,
        onTap: held?.tapped,
        onSelectionChanged: (s, _) => held?.selected(relative(s)),
        contextMenuBuilder: (context, state) =>
            _menu(state, relative, from, to),
      ),
    );
  }

  void _pickWord(EditableTextState state) {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!state.mounted) return;
      if (state.textEditingValue.selection.isCollapsed) {
        state.renderEditable.selectWord(cause: SelectionChangedCause.tap);
      }
      state.hideToolbar();
    });
  }

  Widget _menu(
    EditableTextState state,
    TextSelection Function(TextSelection) relative,
    int from,
    int to,
  ) {
    final held = writing;
    if (held == null) return const SizedBox.shrink();
    if (kIsWeb && displayOf(state.context).roomy) {
      _pickWord(state);
      return const SizedBox.shrink();
    }
    return AdaptiveTextSelectionToolbar.buttonItems(
      anchors: state.contextMenuAnchors,
      buttonItems: [
        if (!kIsWeb)
          for (final (label, _, run) in held.actions(
            relative(state.textEditingValue.selection),
          ))
            ContextMenuButtonItem(
              label: label,
              onPressed: () {
                state.hideToolbar();
                run();
              },
            ),
        for (final item in state.contextMenuButtonItems)
          if (layout.run(from, to).remapped &&
              item.type == ContextMenuButtonType.copy)
            ContextMenuButtonItem(
              type: ContextMenuButtonType.copy,
              onPressed: () {
                state.hideToolbar();
                held.copy(from, to).ignore();
              },
            )
          else
            item,
      ],
    );
  }
}
