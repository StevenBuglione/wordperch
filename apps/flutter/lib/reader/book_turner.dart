import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../ui/haptics.dart';
import '../ui/spread_end.dart';
import 'components.dart';
import 'diagnostics/turn_frames.dart';
import 'display_options.dart';
import 'i18n/language.dart';
import 'kept_place.dart';
import 'page_layout.dart';
import 'page_room.dart';
import 'page_taps.dart';
import 'page_text.dart';
import 'page_turner.dart';
import 'player_pull.dart';
import 'reading_session.dart';

typedef _Leaf = ({int section, int start, bool end});

class BookTurner extends StatefulWidget {
  const BookTurner(
    this.r,
    this.layout, {
    required this.writing,
    required this.endOf,
    this.under,
    required this.margins,
    required this.enabled,
    required this.started,
    this.columns = 1,
    this.gutter = 0,
    super.key,
  });
  final ReadingSession r;
  final PageLayout layout;
  final PageWriting writing;
  final Widget? Function(int section) endOf;
  final Widget? Function(int section, {required bool here})? under;
  final EdgeInsets margins;
  final int columns;
  final double gutter;
  final bool enabled;
  final VoidCallback started;

  @override
  State<BookTurner> createState() => BookTurnerState();
}

class BookTurnerState extends State<BookTurner> {
  final _turner = GlobalKey<PageTurnerState>();
  late final _frames = TurnFrames(r.editions.api);
  ReadingSession get r => widget.r;

  int _steps = 0;
  bool _stepping = false;

  void turn({required bool next}) {
    widget.started();
    _steps += next ? 1 : -1;
    unawaited(_step());
  }

  Future<void> _step() async {
    if (_stepping) return;
    _stepping = true;
    var waits = 0;
    while (mounted && _steps != 0) {
      if (_crossing case final crossing?) await crossing;
      if (!mounted) return;
      if (_layoutOf(r.section) == null) {
        if (++waits > 120) break;
        await WidgetsBinding.instance.endOfFrame;
        continue;
      }
      waits = 0;
      _steps += _turner.currentState?.skip() ?? 0;
      if (_steps == 0) break;
      final next = _steps > 0;
      if (!_more(next: next)) {
        Haptics.limit();
        break;
      }
      _steps -= next ? 1 : -1;
      if (!await _commit(next: next)) break;
    }
    _steps = 0;
    _stepping = false;
  }

  PageLayout? _layoutOf(int section) {
    if (section != r.section) return r.beside[section];
    for (final layout in [r.pages.current, widget.layout]) {
      if (layout != null && identical(layout.source, r.text)) return layout;
    }
    return null;
  }

  ({int start, int end, int previous}) _page(PageLayout layout, int at) =>
      layout.page(at, columns: widget.columns);

  bool _ends(int section) => widget.endOf(section) != null;

  _Leaf get _here {
    final layout = _layoutOf(r.section) ?? widget.layout;
    final length = layout.source.length;
    return (
      section: r.section,
      start: _page(layout, r.offset).start,
      end: length > 0 && r.offset >= length && _ends(r.section),
    );
  }

  _Leaf? _after(_Leaf leaf) {
    final layout = _layoutOf(leaf.section);
    if (layout == null) return null;
    final end = _page(layout, leaf.start).end;
    if (!leaf.end && end < layout.source.length) {
      return (section: leaf.section, start: end, end: false);
    }
    if (!leaf.end && _ends(leaf.section)) {
      return (section: leaf.section, start: leaf.start, end: true);
    }
    final next = _layoutOf(leaf.section + 1);
    return next == null
        ? null
        : (section: leaf.section + 1, start: 0, end: false);
  }

  _Leaf? _before(_Leaf leaf) {
    if (leaf.end) {
      return (section: leaf.section, start: leaf.start, end: false);
    }
    final layout = _layoutOf(leaf.section);
    if (layout == null) return null;
    if (leaf.start > 0) {
      return (
        section: leaf.section,
        start: _page(layout, leaf.start).previous,
        end: false,
      );
    }
    final before = _layoutOf(leaf.section - 1);
    if (before == null) return null;
    return (
      section: leaf.section - 1,
      start: _page(before, before.source.length).start,
      end: false,
    );
  }

  bool _more({required bool next}) {
    final here = _here;
    if (!next) return here.section > 0 || here.start > 0 || here.end;
    return here.section + 1 < r.edition.chapters.length || _after(here) != null;
  }

  Future<bool>? _crossing;

  Future<bool> _commit({required bool next, TurnSheet? to}) =>
      _crossing = _go(next: next, to: to).whenComplete(() => _crossing = null);

  Future<bool> _go({required bool next, TurnSheet? to}) async {
    Haptics.selection();
    final from = r.section;
    final turned = await _move(next: next, to: to);
    if (mounted && (r.section != from || _here.end)) {
      unawaited(keepPlace(context, r));
    }
    return turned;
  }

  Future<bool> _move({required bool next, TurnSheet? to}) async {
    final leaf = switch (to?.id) {
      (_, final _Leaf shown) => shown,
      _ => next ? _after(_here) : _before(_here),
    };
    try {
      if (next && (leaf == null || leaf.end || leaf.section != r.section)) {
        unawaited(r.complete('page', automatic: true));
      }
      if (leaf == null) return await _cross(next: next);
      final layout = _layoutOf(leaf.section)!;
      final at = leaf.end ? layout.source.length : leaf.start;
      if (leaf.section == r.section) {
        r.seek(at);
      } else {
        await r.load(leaf.section, at, ready: layout);
      }
      return true;
    } on Object catch (error) {
      if (mounted) toast(context, humanError(error));
      return false;
    }
  }

  Future<bool> _cross({required bool next}) async {
    final from = r.section, to = from + (next ? 1 : -1);
    if (to < 0 || to >= r.edition.chapters.length) return false;
    final layout = await r.numbered.layoutOf(to);
    if (!mounted || r.section != from) return false;
    if (layout == null) {
      await r.load(to, next ? 0 : -1);
    } else {
      final at = next ? 0 : _page(layout, layout.source.length).start;
      await r.load(to, at, ready: layout);
    }
    return true;
  }

  TurnSheet? _beside({required bool next}) {
    final leaf = next ? _after(_here) : _before(_here);
    return leaf == null ? null : _sheet(leaf);
  }

  TurnSheet _sheet(_Leaf leaf) => (
    id: (r.edition.id, leaf),
    child: Padding(padding: widget.margins, child: _content(leaf)),
  );

  Widget _content(_Leaf leaf) {
    final layout = _layoutOf(leaf.section)!;
    final ending = leaf.end ? widget.endOf(leaf.section) : null;
    if (ending != null) {
      return Center(
        child: SingleChildScrollView(primary: false, child: OwnTap(ending)),
      );
    }
    final end = _page(layout, leaf.start).end;
    if (widget.columns == 1 || layout.pictureOnly) {
      return _side(leaf, layout, leaf.start, end);
    }
    final cut = layout.page(leaf.start).end;
    final under = cut < end ? null : _under(leaf, layout, end);
    if (under != null) {
      return SpreadEnd(
        text: _side(leaf, layout, leaf.start, cut, ends: false),
        under: under,
        gutter: widget.gutter,
        most: math.max(1, layout.size.height),
      );
    }
    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Expanded(child: _side(leaf, layout, leaf.start, cut)),
        SizedBox(width: widget.gutter),
        Expanded(
          child: cut < end
              ? _side(leaf, layout, cut, end)
              : const SizedBox.shrink(),
        ),
      ],
    );
  }

  Widget _side(
    _Leaf leaf,
    PageLayout layout,
    int start,
    int end, {
    bool ends = true,
  }) {
    final here = leaf == _here;
    final text = ReaderPullRegion(
      enabled: here && !widget.writing.selecting,
      child: PageText(
        r,
        layout,
        start: start,
        end: end,
        base: leaf.start,
        href: r.edition.chapters[leaf.section],
        writing: here ? widget.writing : null,
        named: here && start == leaf.start
            ? {
                CustomSemanticsAction(
                  label: context.words.readerPageNext,
                ): () =>
                    turn(next: true),
                CustomSemanticsAction(
                  label: context.words.readerPagePrevious,
                ): () =>
                    turn(next: false),
              }
            : null,
      ),
    );
    return SingleChildScrollView(
      primary: false,
      clipBehavior: Clip.none,
      physics: const NeverScrollableScrollPhysics(),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxHeight: math.max(1, layout.size.height)),
        child: _withUnder(text, ends ? _under(leaf, layout, end) : null),
      ),
    );
  }

  Widget? _under(_Leaf leaf, PageLayout layout, int end) =>
      end < layout.source.length || layout.pictureOnly
      ? null
      : widget.under?.call(leaf.section, here: leaf == _here);

  Widget _withUnder(Widget text, Widget? under) => under == null
      ? text
      : Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            text,
            Flexible(child: under),
          ],
        );

  @override
  Widget build(BuildContext context) {
    final mirrored = widget.layout.direction == TextDirection.rtl;
    void ahead() => turn(next: true);
    void behind() => turn(next: false);
    return Semantics(
      onScrollLeft: mirrored ? behind : ahead,
      onScrollRight: mirrored ? ahead : behind,
      child: Stack(
        fit: StackFit.expand,
        children: [
          ListenableBuilder(
            listenable: r.beside,
            builder: (context, _) => PageTurner(
              key: _turner,
              here: _sheet(_here),
              beside: _beside,
              more: _more,
              commit: _commit,
              style: pageTurnOf(context, r.look),
              paper: PageTone.of(context, r).palette(context).background,
              enabled: widget.enabled,
              mirrored: mirrored,
              started: widget.started,
              moved: _frames.moved,
            ),
          ),
          if (widget.enabled)
            PageTaps(
              mirrored: mirrored,
              moving: () => (_turner.currentState?.position ?? 0) != 0,
              turn: turn,
            ),
        ],
      ),
    );
  }
}
