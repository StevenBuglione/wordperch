import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:material_ui/material_ui.dart';

import '../data/word_lookup.dart';
import '../domain/page_zones.dart';
import '../domain/text_anchor.dart';
import '../ui/clear_top.dart';
import 'book_scroll.dart';
import 'book_turner.dart';
import 'chapter_scroll.dart';
import 'chat/phone_passage.dart';
import 'components.dart';
import 'display_options.dart';
import 'hyphenation.dart';
import 'i18n/language.dart';
import 'page_format.dart';
import 'page_layout.dart';
import 'page_room.dart';
import 'page_text.dart';
import 'page_turn.dart';
import 'passage_tools.dart';
import 'picked_tools.dart';
import 'player_pull.dart';
import 'reading_session.dart';

class PageBody extends StatefulWidget {
  const PageBody(
    this.reader,
    this.note, {
    this.lookup,
    this.still = false,
    this.linkedPassage,
    this.reveal,
    this.turned,
    this.barsShown = false,
    this.ask,
    this.highlight,
    required this.end,
    this.endOf,
    this.under,
    super.key,
  });
  final Widget? Function(int section)? endOf;
  final Widget? Function(int section, {required bool here})? under;
  final bool still, barsShown;
  final VoidCallback? reveal, turned;
  final String? linkedPassage;
  final ReadingSession reader;
  final Widget end;
  final ValueChanged<PickedWord>? lookup;
  final void Function(String quote, bool explain, ReadRange range)? ask;
  final ValueChanged<ReadRange> note;
  final ValueChanged<ReadRange>? highlight;
  @override
  State<PageBody> createState() => _PageBody();
}

class _PageBody extends State<PageBody> {
  PageLayout? layout;
  List<int>? _pendingBreaks;
  Future<void> _hyphenate(PageLayout page) async {
    bool current() => mounted && identical(layout, page);
    final points = await paragraphBreaks(
      page.source,
      page.style,
      page.scaler,
      page.size.width - 1,
      page.markup,
      current: current,
    );
    if (current() && points.isNotEmpty) setState(() => _pendingBreaks = points);
  }

  GlobalKey _tail = GlobalKey();
  TextSelection? _selection;
  TextSelection? get selection => _selection;
  set selection(TextSelection? value) {
    _selection = value;
    widget.reader.openOver.show(
      this,
      open: value != null && !value.isCollapsed,
      close: letGo,
    );
  }

  ({(String, int, int) page, ReadRange words})? _left;

  void _pickAgain((String, int, int) page) {
    final left = _left;
    if (left == null || _selection != null) return;
    final (href, start, end) = left.page;
    final at = widget.reader.offset;
    if (href != page.$1 || at < start || at >= end) {
      _left = null;
      return;
    }
    if (left.page != page) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || _left != left || selectedPage != page) return;
      _left = null;
      setState(
        () => selection = TextSelection(
          baseOffset: left.words.start - start,
          extentOffset: left.words.end - start,
        ),
      );
    });
  }

  void _outgrow() {
    final picked = _selection, page = selectedPage;
    if (picked == null) return;
    if (page != null && picked.isValid && !picked.isCollapsed) {
      _left = (
        page: page,
        words: (start: page.$2 + picked.start, end: page.$2 + picked.end),
      );
    }
    _selection = null;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) selection = _selection;
    });
  }

  void letGo() {
    _left = null;
    FocusManager.instance.primaryFocus?.unfocus(
      disposition: UnfocusDisposition.previouslyFocusedChild,
    );
    setState(() => selection = null);
  }

  (String, int, int)? selectedPage;
  Timer? _visible, _pendingTap;
  double? tapX;
  Offset touchStart = Offset.zero, touchEnd = Offset.zero;
  final _turner = GlobalKey<BookTurnerState>();
  bool get _turns => _turner.currentState != null;

  final _flow = GlobalKey<BookScrollState>();

  void adopt(int section) {
    _flow.currentState?.adopt(section);
    selectedPage = (widget.reader.href, 0, widget.reader.text.length);
  }

  bool _dismissing = false;

  void tap(bool continuous, void Function(bool) turn) {
    _pendingTap?.cancel();
    if (_turns && _dismissing) return;
    final x = tapX, edge = x != null && (x < .22 || x > .78);
    if (_turns && x != null) {
      final zone = PageZone.at(
        x,
        mirrored: layout?.direction == TextDirection.rtl,
      );
      if (zone != PageZone.middle) return turn(zone == PageZone.next);
    }
    _pendingTap = Timer(const Duration(milliseconds: 300), () {
      if (!mounted ||
          widget.reader.focus ||
          selection?.isCollapsed == false ||
          ModalRoute.of(context)?.isCurrent != true) {
        return;
      }
      if (!_turns && !continuous && !widget.barsShown && edge) {
        turn(x > .78);
      } else {
        widget.reveal?.call();
      }
    });
  }

  (String, int, int)? _seen;
  void expose(ReadingSession r, ReadRange visible) {
    if (widget.still) return;
    r.visiblePage = visible;
    final target = (r.href, visible.start, visible.end);
    if (_seen == target) return;
    _seen = target;
    _visible?.cancel();
    _visible = Timer(const Duration(milliseconds: 650), () {
      if (!mounted ||
          r.focus ||
          r.href != target.$1 ||
          ModalRoute.of(context)?.isCurrent != true ||
          WidgetsBinding.instance.lifecycleState != AppLifecycleState.resumed) {
        return;
      }
      if (r.offset >= visible.start && r.offset < visible.end) {
        unawaited(r.journal.observe(r.href, r.text, r.offset, visible.end));
      }
    });
  }

  @override
  void dispose() {
    _pendingTap?.cancel();
    _visible?.cancel();
    widget.reader.openOver.forget(this);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final r = widget.reader, d = displayOf(context);
    final ink = PageTone.of(context, r).palette(context).ink;
    final question = PhoneQuestionSlot.passageOf(context, r.href, r.text);
    final format = PageFormat(context, r);
    final continuous = format.continuous, columns = format.columns;
    final gutter = format.gutter;
    final room = PageRoom.of(context);
    final above = room?.top ?? 0, below = room?.foot ?? 0;
    final turns =
        room != null &&
        !continuous &&
        (columns == 1 || d.couch || d.roomy) &&
        !widget.still &&
        widget.endOf != null;
    final flows =
        room != null && continuous && !widget.still && widget.endOf != null;
    return Center(
      child: ConstrainedBox(
        constraints: BoxConstraints(
          maxWidth: turns ? double.infinity : format.maxWidth,
        ),
        child: Padding(
          padding: EdgeInsets.symmetric(horizontal: turns ? 0 : format.inset),
          child: LayoutBuilder(
            builder: (c, b) {
              final height = b.maxHeight - above - below;
              final wide = turns
                  ? math.min(b.maxWidth, format.maxWidth) - 2 * format.inset
                  : b.maxWidth;
              final side = (b.maxWidth - wide) / 2;
              if (height < 50 || wide < 30) {
                return const SizedBox.shrink();
              }
              final size = Size(
                (wide - (columns - 1) * gutter) / columns,
                height,
              );
              final current = format.resolve(
                size,
                breaks: selection?.isCollapsed == false ? null : _pendingBreaks,
              );
              if (layout != current) {
                layout = current;
                _pendingBreaks = null;
                if (current.autoHyphens && current.hyphens.isEmpty) {
                  unawaited(_hyphenate(current));
                }
              }
              if (current.shape != null && !widget.still) {
                WidgetsBinding.instance.addPostFrameCallback((_) {
                  if (!mounted || layout != current) return;
                  r.numbered.follow(current);
                  if (turns || flows) {
                    unawaited(r.beside.follow(current, flowing: flows));
                  }
                });
              }
              final page = current.page(r.offset, columns: columns);
              final selectionBase = continuous ? 0 : page.start;
              final selectionEnd = continuous ? r.text.length : page.end;
              final visible = (r.href, selectionBase, selectionEnd);
              if (selectedPage != visible) {
                if (!continuous && page.end == r.text.length) {
                  _tail = GlobalKey();
                }
                _outgrow();
                selectedPage = visible;
              }
              _pickAgain(visible);
              if (!continuous) expose(r, (start: page.start, end: page.end));
              void turn(bool next) {
                if (_turner.currentState case final turner? when turns) {
                  return turner.turn(next: next);
                }
                widget.turned?.call();
                _left = null;
                if (selection != null) setState(() => selection = null);
                if (next) {
                  if (page.end < r.text.length) {
                    r.seek(page.end);
                  } else {
                    final footer = _tail.currentContext;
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
                }
              }

              r.turnPage = (next) {
                if (mounted) turn(next);
              };
              PickedWord? picked(TextSelection? s) {
                if (widget.lookup == null ||
                    s == null ||
                    !s.isValid ||
                    s.isCollapsed) {
                  return null;
                }
                return PickedWord.from(r.text, (
                  start: selectionBase + s.start,
                  end: selectionBase + s.end,
                ));
              }

              ReadRange? picks() => switch (selection) {
                final s? when s.isValid && !s.isCollapsed => (
                  start: selectionBase + s.start,
                  end: selectionBase + s.end,
                ),
                _ => null,
              };
              r.copySelected = () {
                final range = mounted ? picks() : null;
                if (range == null) return false;
                copyPassage(context, r.text, range, 0, r.text.length).ignore();
                return true;
              };
              final selected = selection;
              final pickedWord = picked(selected);
              void annotate() {
                if (selected != null &&
                    selected.isValid &&
                    !selected.isCollapsed) {
                  widget.note((
                    start: selectionBase + selected.start,
                    end: selectionBase + selected.end,
                  ));
                } else {
                  widget.note((start: selectionBase, end: selectionEnd));
                }
              }

              List<PassageAction> actions(TextSelection? value) {
                if (value == null ||
                    !value.isValid ||
                    value.isCollapsed ||
                    value.end > selectionEnd - selectionBase) {
                  return [];
                }
                final range = (
                  start: selectionBase + value.start,
                  end: selectionBase + value.end,
                );
                if (!validOffsets(r.text, range.start, range.end)) return [];
                final existing = r.markup?.overlap(range.start, range.end);
                final source = r.text;
                final chapter = r.href;
                final words = selectedWords(
                  source,
                  d.roomy ? wholeWords(source, range) : range,
                );
                void leaveFor(VoidCallback action) {
                  if (!d.roomy) letGo();
                  action();
                }

                void ask(bool explain) {
                  if (!mounted ||
                      words == null ||
                      r.text != source ||
                      r.href != chapter) {
                    return;
                  }
                  leaveFor(
                    () => widget.ask?.call(
                      source.substring(words.start, words.end),
                      explain,
                      words,
                    ),
                  );
                }

                return [
                  if (widget.highlight != null)
                    (
                      existing == null
                          ? context.words.readerOriginalHighlight
                          : existing.body.trim().isEmpty
                          ? context.words.readerHighlightedHere
                          : context.words.readerYourNote,
                      Icons.border_color_outlined,
                      () => leaveFor(() => widget.highlight!(range)),
                    ),
                  if (words != null)
                    (
                      context.words.clientAddNote,
                      Icons.edit_note,
                      () => leaveFor(() => widget.note(words)),
                    ),
                  if (widget.ask != null && words != null) ...[
                    (
                      kIsWeb
                          ? context.words.readerAskSelection
                          : context.words.aiFeatureAsk,
                      Icons.chat_bubble_outline,
                      () => ask(false),
                    ),
                    (
                      context.words.aiFeatureExplain,
                      Icons.lightbulb_outline,
                      () => ask(true),
                    ),
                  ],
                  if (kIsWeb && d.roomy)
                    (
                      context.words.composerCopyAnswer,
                      Icons.copy_outlined,
                      () =>
                          copyPassage(context, source, range, 0, source.length),
                    ),
                  if (picked(value) case final PickedWord word)
                    (
                      context.words.clientLookUp,
                      Icons.menu_book_outlined,
                      () => widget.lookup!(word),
                    ),
                ];
              }

              final tools = kIsWeb && !d.couch
                  ? actions(selected)
                  : const <PassageAction>[];
              final writing = PageWriting(
                question: question,
                ink: ink,
                selecting: selection?.isCollapsed == false,
                tapped: d.couch ? null : () => tap(continuous, turn),
                selected: (s) {
                  if (!s.isCollapsed) _pendingTap?.cancel();
                  if (mounted) setState(() => selection = s);
                },
                actions: actions,
                copy: (from, to) =>
                    copyPassage(context, r.text, picks(), from, to),
                picked: picks(),
              );
              Widget passage(
                int section,
                PageLayout layout,
                int start,
                int end,
              ) => ReaderPullRegion(
                enabled: selection?.isCollapsed != false,
                startsBook: () => _flow.currentState?.startsBook ?? false,
                child: PageText(
                  r,
                  layout,
                  start: start,
                  end: end,
                  href: r.edition.chapters[section],
                  writing: section == r.section
                      ? writing
                      : writing.elsewhere(() => adopt(section)),
                ),
              );
              void scrolled(ReadRange range, bool moved) {
                if (selection case final s?
                    when s.end <= range.start || s.start >= range.end) {
                  setState(() => selection = null);
                }
                if (moved && r.offset != range.start) r.seek(range.start);
                expose(r, range);
              }

              final linked =
                  d.mobile &&
                  (r.returningToWord ||
                      widget.linkedPassage == '${r.href}#${r.offset}');
              Widget render(int start, int end) {
                final surface = PageText(
                  r,
                  current,
                  start: start,
                  end: end,
                  base: selectionBase,
                  writing: writing,
                );
                if (!d.mobile) return surface;
                return ReaderPullRegion(
                  enabled: selection?.isCollapsed != false,
                  child: surface,
                );
              }

              Widget spread() {
                if (columns == 1 || current.pictureOnly) {
                  return render(page.start, page.end);
                }
                final cut = current.page(page.start).end;
                return Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Expanded(child: render(page.start, cut)),
                    SizedBox(width: gutter),
                    Expanded(
                      child: cut < page.end
                          ? render(cut, page.end)
                          : const SizedBox.shrink(),
                    ),
                  ],
                );
              }

              final tailContent = KeyedSubtree(key: _tail, child: widget.end);
              final surface = flows
                  ? BookScroll(
                      r,
                      current,
                      room,
                      key: _flow,
                      text: passage,
                      endOf: widget.endOf!,
                      under: widget.under,
                      changed: scrolled,
                      selecting: selection?.isCollapsed == false,
                      showContext: linked,
                    )
                  : continuous
                  ? ChapterScroll(
                      current,
                      r.offset,
                      render,
                      tailContent,
                      scrolled,
                      key: ValueKey((r.href, current)),
                      room: room,
                      selection: question,
                      showContext: linked,
                    )
                  : spread();
              Widget pageSurface = continuous
                  ? ClearTop(
                      enabled: room != null,
                      clock: MediaQuery.paddingOf(context).top,
                      child: surface,
                    )
                  : surface;
              if (!continuous && !turns && page.end == r.text.length) {
                pageSurface = SingleChildScrollView(
                  key: ValueKey((r.href, page.start)),
                  primary: false,
                  child: Column(
                    children: [
                      ConstrainedBox(
                        constraints: BoxConstraints(maxHeight: size.height),
                        child: surface,
                      ),
                      tailContent,
                    ],
                  ),
                );
              }
              if (turns) {
                pageSurface = BookTurner(
                  r,
                  current,
                  key: _turner,
                  columns: columns,
                  gutter: gutter,
                  writing: writing,
                  endOf: widget.endOf!,
                  under: widget.under,
                  margins: EdgeInsets.fromLTRB(side, above, side, below),
                  enabled: selection?.isCollapsed != false,
                  started: () {
                    widget.turned?.call();
                    if (selection != null) letGo();
                  },
                );
              } else if (!continuous) {
                pageSurface = Padding(
                  padding: EdgeInsets.fromLTRB(side, above, side, below),
                  child: PageFade(
                    key: ValueKey((r.href, current)),
                    start: page.start,
                    child: pageSurface,
                  ),
                );
              }
              final canSwipe =
                  !continuous && !turns && selection?.isCollapsed != false;
              return Stack(
                fit: StackFit.expand,
                children: [
                  Listener(
                    onPointerDown: (e) {
                      tapX = e.position.dx / d.w;
                      touchStart = touchEnd = e.localPosition;
                      _pendingTap?.cancel();
                      _dismissing = selection?.isCollapsed == false;
                    },
                    onPointerMove: (e) => touchEnd = e.localPosition,
                    child: GestureDetector(
                      excludeFromSemantics: true,
                      behavior: HitTestBehavior.opaque,
                      onTap: () => tap(continuous, turn),
                      child: pageSurface,
                    ),
                  ),
                  if (canSwipe)
                    PageSwipe(
                      key: ValueKey(visible),
                      width: b.maxWidth,
                      turn: turn,
                    ),
                  if (selected != null &&
                      !selected.isCollapsed &&
                      (tools.isNotEmpty || !pageMeetsEdges(context)))
                    PickedTools(
                      tools: tools,
                      ink: ink,
                      paper: PageTone.of(
                        context,
                        r,
                      ).palette(context).background,
                      margins: EdgeInsets.fromLTRB(side, above, side, below),
                      placed: d.mobile && !d.short
                          ? passageAlignment(
                              touchStart.dy - above,
                              touchEnd.dy - above,
                              height,
                            )
                          : Alignment.bottomCenter,
                      over: d.roomy
                          ? Rect.fromPoints(touchStart, touchEnd)
                          : null,
                      close: letGo,
                      note: annotate,
                      lookUp: pickedWord == null
                          ? null
                          : () => widget.lookup!(pickedWord),
                    ),
                ],
              );
            },
          ),
        ),
      ),
    );
  }
}
