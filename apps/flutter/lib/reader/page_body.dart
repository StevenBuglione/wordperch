import '../speech/dictation.dart';
import 'i18n/language.dart';
import 'passage_tools.dart';
import 'package:flutter/foundation.dart' show kIsWeb;
import 'chapter_surface.dart';
import '../data/word_lookup.dart';
import 'dart:async';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../domain/text_anchor.dart';
import '../features/reader/word_stage.dart';
import '../kit.dart';
import 'components.dart';
import 'display_options.dart';
import 'page_layout.dart';
import 'reading_session.dart';

class PageBody extends StatefulWidget {
  const PageBody(
    this.reader,
    this.note,
    this.load, {
    this.lookup,
    this.speak,
    this.ask,
    this.highlight,
    required this.end,
    super.key,
  });
  final ReadingSession reader;
  final Widget end;
  final ValueChanged<PickedWord>? lookup;
  final void Function(String quote, bool explain)? ask;
  final ValueChanged<ReadRange> note;
  final ValueChanged<ReadRange>? speak;
  final ValueChanged<ReadRange>? highlight;
  final void Function(int chapter, int offset) load;
  @override
  State<PageBody> createState() => _PageBody();
}

class _PageBody extends State<PageBody> {
  late final mic = Dictation().available();
  PageLayout? layout;
  final tail = GlobalKey();
  TextSelection? selection;
  (String, int, int)? selectedPage;
  Timer? _visible;
  double drag = 0;
  int origin = 0;
  @override
  void dispose() {
    _visible?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final r = widget.reader, d = displayOf(context);
    if (r.focus) {
      r.visiblePage = wordAt(r.text, r.offset)?.sentence;
      _visible?.cancel();
      selectedPage = null;
      return GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: r.toggle,
        onVerticalDragStart: (e) {
          origin = e.localPosition.dx >= context.size!.width - 60
              ? r.look.speedIndex
              : -1;
          drag = 0;
        },
        onVerticalDragUpdate: (e) {
          drag += e.delta.dy;
          if (origin >= 0 && drag.abs() > 20) {
            r.paceStep(origin - (drag / 42).round());
          }
        },
        onHorizontalDragEnd: (s) =>
            r.sentence((s.primaryVelocity ?? 0) < 0 ? 1 : -1),
        child: Center(
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 22),
            child: PivotWord(d, r.word, r.prefs, serif: r.look.focusSerif),
          ),
        ),
      );
    }
    final look = r.look, ink = pageInk(r);
    final normal = type(
      (d.couch
              ? 34.0
              : d.mobile
              ? 21.0
              : 25.0) *
          look.scale,
      book: look.serif,
      bold: MediaQuery.boldTextOf(context),
      color: ink,
      height: 1.47 * look.spacing,
    );
    final style = normal.copyWith(
      fontFamily: r.pageFamily,
      letterSpacing: normal.fontSize! * look.letters,
      wordSpacing: normal.fontSize! * look.wordSpace,
    );
    final scaler = MediaQuery.textScalerOf(context);
    return Center(
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: d.couch ? 1250 : 798),
        child: Padding(
          padding: EdgeInsets.symmetric(
            horizontal: look.inset(d.mobile ? 21 : 38).clamp(8, d.w * .22),
          ),
          child: LayoutBuilder(
            builder: (c, b) {
              if (b.maxHeight < 50 || b.maxWidth < 30) {
                return const SizedBox.shrink();
              }
              final old = layout;
              if (old == null ||
                  old.style != style ||
                  old.scaler != scaler ||
                  old.size != Size(b.maxWidth, b.maxHeight - 48) ||
                  old.markup != r.markup ||
                  old.dropCaps != look.dropCaps ||
                  old.justify != look.justify ||
                  old.source != r.text) {
                layout = PageLayout(
                  r.text,
                  style,
                  scaler,
                  Size(b.maxWidth, b.maxHeight - 48),
                  markup: r.markup,
                  dropCaps: look.dropCaps,
                  justify: look.justify,
                );
              }
              final page = layout!.page(r.offset);
              r.visiblePage = (start: page.start, end: page.end);
              // Late markup or highlight responses can rebuild the layout while
              // the same selectable page is still mounted. Keep its actions for
              // as long as the underlying text range survives.
              final visible = (r.href, page.start, page.end);
              if (selectedPage != visible) {
                selection = null;
                selectedPage = visible;
                _visible?.cancel();
                _visible = Timer(const Duration(milliseconds: 650), () {
                  if (!mounted ||
                      r.focus ||
                      ModalRoute.of(context)?.isCurrent != true ||
                      WidgetsBinding.instance.lifecycleState !=
                          AppLifecycleState.resumed) {
                    return;
                  }
                  if (r.offset >= page.start && r.offset < page.end) {
                    unawaited(
                      r.journal.observe(r.href, r.text, r.offset, page.end),
                    );
                  }
                });
              }
              void turn(bool next) {
                if (next) {
                  if (page.end < r.text.length) {
                    r.seek(page.end);
                  } else if (r.section + 1 < r.edition.chapters.length) {
                    widget.load(r.section + 1, 0);
                  } else {
                    final footer = tail.currentContext;
                    if (footer != null) {
                      Scrollable.ensureVisible(
                        footer,
                        alignment: 1,
                        duration: MediaQuery.disableAnimationsOf(context)
                            ? Duration.zero
                            : const Duration(milliseconds: 220),
                      );
                    }
                    r.seek(page.end);
                  }
                } else if (page.start > 0) {
                  r.seek(page.previous);
                } else if (r.section > 0) {
                  widget.load(r.section - 1, -1);
                }
              }

              if (d.couch) {
                r.turnPage = (next) {
                  if (mounted) turn(next);
                };
              }
              PickedWord? picked(TextSelection? s) {
                if (widget.lookup == null ||
                    s == null ||
                    !s.isValid ||
                    s.isCollapsed) {
                  return null;
                }
                return PickedWord.from(r.text, (
                  start: page.start + s.start,
                  end: page.start + s.end,
                ));
              }

              final selected = selection;
              final pickedWord = picked(selected);
              void annotate() {
                if (selected != null &&
                    selected.isValid &&
                    !selected.isCollapsed) {
                  widget.note((
                    start: page.start + selected.start,
                    end: page.start + selected.end,
                  ));
                } else {
                  widget.note((start: page.start, end: page.end));
                }
              }

              List<PassageAction> actions(TextSelection? value) {
                if (value == null ||
                    !value.isValid ||
                    value.isCollapsed ||
                    value.end > page.end - page.start) {
                  return [];
                }
                final range = (
                  start: page.start + value.start,
                  end: page.start + value.end,
                );
                if (!validOffsets(r.text, range.start, range.end)) return [];
                final existing = r.markup?.overlap(range.start, range.end);
                final quote =
                    (existing?.quote ??
                            r.text.substring(range.start, range.end))
                        .trim();
                return [
                  if (widget.highlight != null)
                    (
                      existing == null
                          ? 'Highlight'
                          : existing.body.trim().isEmpty
                          ? 'Highlighted'
                          : 'Your note',
                      Icons.border_color_outlined,
                      () => widget.highlight!(range),
                    ),
                  ('Add note', Icons.edit_note, () => widget.note(range)),
                  if (widget.ask != null && quote.isNotEmpty) ...[
                    (
                      'Ask about selection',
                      Icons.chat_bubble_outline,
                      () => widget.ask!(quote, false),
                    ),
                    (
                      'Explain',
                      Icons.lightbulb_outline,
                      () => widget.ask!(quote, true),
                    ),
                  ],
                  if (picked(value) case final PickedWord word)
                    (
                      'Look up',
                      Icons.menu_book_outlined,
                      () => widget.lookup!(word),
                    ),
                ];
              }

              final tools = kIsWeb && !d.couch
                  ? actions(selected)
                  : const <PassageAction>[];
              final surface = SizedBox(
                width: double.infinity,
                child: ClipRect(
                  child: ChapterSurface(
                    reader: r,
                    layout: layout!,
                    start: page.start,
                    end: page.end,
                    buildText: (from, to) {
                      TextSelection relative(TextSelection s) => !s.isValid
                          ? s
                          : s.copyWith(
                              baseOffset: s.baseOffset + from - page.start,
                              extentOffset: s.extentOffset + from - page.start,
                            );
                      final hint = r.markup?.highlighted(
                        from,
                        to,
                        full: r.look.enabled('detail'),
                      );
                      final passage = SelectableText.rich(
                        layout!.span(from, to),
                        key: ValueKey((r.href, from, to)),
                        style: style,
                        textAlign: look.justify
                            ? TextAlign.justify
                            : TextAlign.start,
                        onSelectionChanged: (s, _) {
                          if (mounted) {
                            setState(() => selection = relative(s));
                          }
                        },
                        contextMenuBuilder: (context, state) =>
                            AdaptiveTextSelectionToolbar.buttonItems(
                              anchors: state.contextMenuAnchors,
                              buttonItems: [
                                if (!kIsWeb)
                                  for (final (label, _, run) in actions(
                                    relative(state.textEditingValue.selection),
                                  ))
                                    ContextMenuButtonItem(
                                      label: label,
                                      onPressed: () {
                                        state.hideToolbar();
                                        run();
                                      },
                                    ),
                                ...state.contextMenuButtonItems,
                              ],
                            ),
                      );
                      return hint == null
                          ? passage
                          : Semantics(hint: hint, child: passage);
                    },
                  ),
                ),
              );
              final content = GestureDetector(
                behavior: HitTestBehavior.opaque,
                onHorizontalDragEnd: (s) {
                  if ((s.primaryVelocity ?? 0).abs() > 100) {
                    turn(s.primaryVelocity! < 0);
                  }
                },
                child: Column(
                  children: [
                    Expanded(
                      child: page.end == r.text.length
                          ? SingleChildScrollView(
                              key: ValueKey((r.href, page.start)),
                              primary: false,
                              child: Column(
                                children: [
                                  ConstrainedBox(
                                    constraints: BoxConstraints(
                                      maxHeight: b.maxHeight - 48,
                                    ),
                                    child: surface,
                                  ),
                                  KeyedSubtree(key: tail, child: widget.end),
                                ],
                              ),
                            )
                          : surface,
                    ),
                    if (tools.isNotEmpty)
                      PassageTools(tools, ink, () {
                        FocusManager.instance.primaryFocus?.unfocus();
                        setState(() => selection = null);
                      })
                    else
                      Row(
                        mainAxisAlignment: MainAxisAlignment.spaceBetween,
                        children: [
                          circle(
                            context.words.tvRemotePreviousPage,
                            Icons.chevron_left,
                            () => turn(false),
                            flat: true,
                            tint: ink,
                          ),
                          if (d.couch)
                            FutureBuilder<bool>(
                              future: mic,
                              builder: (context, ready) {
                                final prompt =
                                    widget.speak != null && ready.data == true;
                                return action(
                                  prompt
                                      ? context.words.tvReaderSpeakNote
                                      : context.words.tvReaderNote,
                                  Icons.edit_note,
                                  prompt
                                      ? () => widget.speak!((
                                          start: page.start,
                                          end: page.end,
                                        ))
                                      : annotate,
                                  flat: true,
                                  tint: ink,
                                  tv: true,
                                );
                              },
                            ),
                          if (pickedWord != null)
                            circle(
                              context.words.clientLookUp,
                              Icons.menu_book_outlined,
                              () => widget.lookup!(pickedWord),
                              flat: true,
                              tint: ink,
                            ),
                          if (selected != null &&
                              !selected.isCollapsed &&
                              !d.couch)
                            action(
                              context.words.clientAddNote,
                              Icons.edit_note,
                              annotate,
                              flat: true,
                              tint: ink,
                            )
                          else
                            text(
                              '${(100 * r.fraction).round()}%',
                              15,
                              color: ink.withValues(alpha: .7),
                            ),
                          circle(
                            context.words.tvRemoteNextPage,
                            Icons.chevron_right,
                            () => turn(true),
                            flat: true,
                            tint: ink,
                          ),
                        ],
                      ),
                  ],
                ),
              );
              if (!d.couch) return content;
              return Focus(
                autofocus: true,
                onKeyEvent: (node, event) {
                  if (!node.hasPrimaryFocus || event is KeyUpEvent) {
                    return KeyEventResult.ignored;
                  }
                  final key = event.logicalKey;
                  if (key == LogicalKeyboardKey.arrowLeft ||
                      key == LogicalKeyboardKey.arrowRight) {
                    turn(key == LogicalKeyboardKey.arrowRight);
                    return KeyEventResult.handled;
                  }
                  return KeyEventResult.ignored;
                },
                child: content,
              );
            },
          ),
        ),
      ),
    );
  }
}
