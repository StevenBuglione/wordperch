import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'components.dart';
import 'display_options.dart';
import 'page_layout.dart';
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
    required this.margins,
    required this.enabled,
    required this.started,
    super.key,
  });
  final ReadingSession r;
  final PageLayout layout;
  final PageWriting writing;
  final Widget Function(int section) endOf;
  final EdgeInsets margins;
  final bool enabled;
  final VoidCallback started;

  @override
  State<BookTurner> createState() => BookTurnerState();
}

class BookTurnerState extends State<BookTurner> {
  final _turner = GlobalKey<PageTurnerState>();
  final _apart = Expando<bool>();
  ReadingSession get r => widget.r;

  void turn({required bool next}) => _turner.currentState?.turn(next: next);

  PageLayout? _layoutOf(int section) =>
      section == r.section ? widget.layout : r.beside[section];

  bool _endApart(PageLayout layout) => _apart[layout] ??= _measureEnd(layout);

  bool _measureEnd(PageLayout layout) {
    final page = layout.page(layout.source.length);
    if (layout.pictures(page.start, page.end).isNotEmpty) return true;
    final painter = layout.measure(page.start, page.end);
    final left = layout.size.height - painter.height;
    painter.dispose();
    return left < 150 + layout.scaler.scale(60);
  }

  _Leaf get _here {
    final length = r.text.length;
    return (
      section: r.section,
      start: widget.layout.page(r.offset).start,
      end: length > 0 && r.offset >= length && _endApart(widget.layout),
    );
  }

  _Leaf? _after(_Leaf leaf) {
    final layout = _layoutOf(leaf.section);
    if (layout == null) return null;
    final end = layout.page(leaf.start).end;
    if (!leaf.end && end < layout.source.length) {
      return (section: leaf.section, start: end, end: false);
    }
    if (!leaf.end && _endApart(layout)) {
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
        start: layout.page(leaf.start).previous,
        end: false,
      );
    }
    final before = _layoutOf(leaf.section - 1);
    if (before == null) return null;
    return (
      section: leaf.section - 1,
      start: before.page(before.source.length).start,
      end: _endApart(before),
    );
  }

  bool _more({required bool next}) {
    final here = _here;
    if (!next) return here.section > 0 || here.start > 0 || here.end;
    return here.section + 1 < r.edition.chapters.length || _after(here) != null;
  }

  Future<void> _commit({required bool next}) async {
    final here = _here, leaf = next ? _after(here) : _before(here);
    try {
      if (next && (leaf == null || leaf.end || leaf.section != r.section)) {
        unawaited(r.complete('page', automatic: true));
      }
      if (leaf == null) {
        if (_more(next: next)) {
          await r.load(r.section + (next ? 1 : -1), next ? 0 : -1);
        }
        return;
      }
      final layout = _layoutOf(leaf.section)!;
      final at = leaf.end ? layout.source.length : leaf.start;
      if (leaf.section == r.section) {
        r.seek(at);
      } else {
        await r.load(leaf.section, at, ready: layout);
      }
    } on Object catch (error) {
      if (mounted) toast(context, humanError(error));
    }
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
    if (leaf.end) {
      return Center(
        child: SingleChildScrollView(
          primary: false,
          child: widget.endOf(leaf.section),
        ),
      );
    }
    final here = leaf == _here, end = layout.page(leaf.start).end;
    final text = ReaderPullRegion(
      enabled: here && !widget.writing.selecting,
      child: PageText(
        r,
        layout,
        start: leaf.start,
        end: end,
        base: leaf.start,
        href: r.edition.chapters[leaf.section],
        writing: here ? widget.writing : null,
      ),
    );
    final closes = end == layout.source.length && !_endApart(layout);
    return SingleChildScrollView(
      primary: false,
      physics: const NeverScrollableScrollPhysics(),
      child: Column(
        children: [
          ConstrainedBox(
            constraints: BoxConstraints(
              maxHeight: math.max(1, layout.size.height),
            ),
            child: text,
          ),
          if (closes) widget.endOf(leaf.section),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: r.beside,
    builder: (context, _) => PageTurner(
      key: _turner,
      here: _sheet(_here),
      beside: _beside,
      more: _more,
      commit: _commit,
      style: r.look.turn,
      paper: PageTone.of(r).palette(context).background,
      enabled: widget.enabled,
      mirrored: widget.layout.direction == TextDirection.rtl,
      started: widget.started,
    ),
  );
}
