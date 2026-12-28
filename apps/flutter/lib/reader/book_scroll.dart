import 'dart:async';

import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import '../data/reading_settings.dart';
import '../domain/text_anchor.dart';
import 'diagnostics/turn_frames.dart';
import 'kept_place.dart';
import 'page_layout.dart';
import 'page_room.dart';
import 'reading_session.dart';

typedef _Chapter = ({int section, PageLayout layout});
typedef _Place = ({_Chapter chapter, ReadRange seen});

class BookScroll extends StatefulWidget {
  BookScroll(
    this.r,
    this.layout,
    this.room, {
    required this.text,
    required this.endOf,
    this.under,
    required this.changed,
    required this.selecting,
    this.showContext = false,
    super.key,
  }) : section = r.section,
       offset = r.offset;
  final ReadingSession r;
  final PageLayout layout;
  final PageRoom room;
  final int section, offset;
  final Widget Function(int section, PageLayout layout, int start, int end)
  text;
  final Widget? Function(int section) endOf;
  final Widget? Function(int section, {required bool here})? under;
  final void Function(ReadRange visible, bool moved) changed;
  final bool selecting, showContext;

  @override
  State<BookScroll> createState() => BookScrollState();
}

class BookScrollState extends State<BookScroll> {
  final _above = <_Chapter>[], _below = <_Chapter>[];
  final _parts = <_PartState>{};
  late _Chapter _first;
  late int _origin;
  late double _base;
  late ScrollController _scroll;
  GlobalKey _center = GlobalKey();
  (int, int)? _reported;
  int? _held;
  bool _queued = false, _moved = false, _ended = false;

  late final _frames = TurnFrames(r.editions.api);
  ReadingSession get r => widget.r;
  Iterable<_Chapter> get _chapters => [..._above.reversed, _first, ..._below];

  @override
  void initState() {
    super.initState();
    r.beside.addListener(_join);
    _open(context: widget.showContext);
    _queue(user: false);
  }

  void _open({bool context = false}) {
    _above.clear();
    _below.clear();
    _first = (section: widget.section, layout: widget.layout);
    final geometry = widget.layout.geometry;
    _origin = geometry.indexAt(widget.offset);
    final part = geometry.part(_origin)!;
    _base = part.top - part.lead;
    _center = GlobalKey();
    _held = _reported = null;
    _scroll = ScrollController(
      initialScrollOffset:
          (context
              ? geometry.passagePosition(widget.offset)
              : geometry.position(widget.offset)) -
          _base,
      keepScrollOffset: false,
    );
  }

  @override
  void didUpdateWidget(BookScroll oldWidget) {
    super.didUpdateWidget(oldWidget);
    final old = oldWidget;
    final chapter = _chapters
        .where((chapter) => chapter.section == widget.section)
        .firstOrNull;
    final at = (widget.section, widget.offset);
    final kept = identical(chapter?.layout, widget.layout);
    if (kept && (at == _reported || at == (old.section, old.offset))) return;
    if (kept && widget.section == _first.section) {
      final target = widget.layout.geometry.position(widget.offset) - _base;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!mounted || !_scroll.hasClients) return;
        _reported = null;
        _scroll.jumpTo(target);
        _queue(user: false);
      });
      return;
    }
    final before = _scroll;
    WidgetsBinding.instance.addPostFrameCallback((_) => before.dispose());
    _open();
    _queue(user: false);
  }

  bool get startsBook {
    final first = _chapters.first.section;
    return first == 0 || r.beside.missing(first - 1);
  }

  void _join() {
    if (!mounted || !identical(r.beside[widget.section], widget.layout)) return;
    final ahead = _chapters.last.section + 1;
    final behind = _chapters.first.section - 1;
    final next = r.beside[ahead], before = r.beside[behind];
    final whole = before != null && before.geometry.complete;
    if (next == null && !whole) return;
    setState(() {
      if (next != null) _below.add((section: ahead, layout: next));
      if (whole) {
        _above.add((section: behind, layout: before));
      }
    });
  }

  void adopt(int section) {
    if (section == r.section) return;
    final chapter = _chapters.firstWhere((c) => c.section == section);
    _held = section;
    _enter((chapter: chapter, seen: _seenIn(chapter)));
  }

  void _enter(_Place place) {
    final (section: section, layout: layout) = place.chapter;
    _reported = (section, place.seen.start);
    unawaited(r.load(section, place.seen.start, ready: layout));
  }

  double _topOf(_PartState part) =>
      (part.context.findRenderObject()! as RenderBox)
          .localToGlobal(Offset.zero, ancestor: context.findRenderObject())
          .dy;

  bool _shows(_PartState part) {
    final sliver = part.context.findAncestorRenderObjectOfType<RenderSliver>();
    return (sliver?.geometry?.visible ?? false) && _topOf(part).isFinite;
  }

  ReadRange _seenIn(_Chapter chapter) {
    final layout = chapter.layout, geometry = layout.geometry;
    final top = widget.room.top;
    double? start;
    for (final part in _parts.where(_shows)) {
      if (part.widget.section != chapter.section) continue;
      final at = part.widget.part;
      start = at.top - at.lead + top - _topOf(part);
      break;
    }
    return geometry.visible(
      (start ?? 0).clamp(0, double.infinity),
      layout.size.height,
    );
  }

  _Place? _where() {
    final top = widget.room.top + .5;
    _PartState? above, below;
    double highest = double.negativeInfinity, lowest = double.infinity;
    var held = false;
    for (final part in _parts.where(_shows)) {
      final at = _topOf(part);
      if (at <= top && at > highest) (above, highest) = (part, at);
      if (at > top && at < lowest) (below, lowest) = (part, at);
      held |=
          part.widget.section == _held &&
          at < widget.room.top + widget.layout.size.height &&
          at + part.widget.height > top;
    }
    final inside = above != null && highest + above.widget.height > top;
    final sections = {
      if (above != null) above.widget.section,
      if (!inside && below != null) below.widget.section,
    };
    final section = held && widget.selecting
        ? _held
        : sections.contains(r.section)
        ? r.section
        : sections.firstOrNull;
    final chapter = _chapters.where((c) => c.section == section).firstOrNull;
    return chapter == null ? null : (chapter: chapter, seen: _seenIn(chapter));
  }

  void _queue({required bool user}) {
    _moved |= user;
    if (_queued) return;
    _queued = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _queued = false;
      if (!mounted || !_scroll.hasClients) return;
      final place = _where(), moved = _moved;
      _moved = false;
      if (place == null) return;
      final section = place.chapter.section;
      if (section != r.section) {
        if (!moved) return;
        if (section > r.section) {
          unawaited(r.complete('page', automatic: true));
        }
        _enter(place);
        unawaited(keepPlace(context, r));
      } else if (moved) {
        _reported = (section, place.seen.start);
      }
      widget.changed(place.seen, moved);
      if (moved) _closing();
    });
  }

  @override
  void dispose() {
    r.beside.removeListener(_join);
    _scroll.dispose();
    super.dispose();
  }

  Widget? _tile(_Chapter chapter, int index) {
    final (section: section, layout: layout) = chapter;
    final part = layout.geometry.part(index);
    if (part == null) return null;
    return _Part(
      section,
      part,
      _parts,
      child: Padding(
        padding: EdgeInsets.only(top: part.lead),
        child: SizedBox(
          height: part.height,
          child: widget.text(section, layout, part.start, part.end),
        ),
      ),
    );
  }

  Widget _gap(double height) =>
      SliverToBoxAdapter(child: SizedBox(height: height));

  Widget _end(int section) {
    final end =
        widget.endOf(section) ?? widget.under?.call(section, here: true);
    return SliverToBoxAdapter(
      key: ValueKey(('end', section)),
      child: end == null
          ? null
          : Listener(onPointerDown: (_) => adopt(section), child: end),
    );
  }

  void _closing() {
    final last = r.section + 1 == r.edition.chapters.length;
    final ended = last && _scroll.position.extentAfter < 1;
    if (ended && !_ended) unawaited(r.complete('page', automatic: true));
    _ended = ended;
  }

  Widget _before(_Chapter chapter, int count) => SliverList.builder(
    key: ValueKey(('before', chapter.section)),
    itemCount: count,
    itemBuilder: (_, i) => _tile(chapter, count - i - 1),
  );

  List<Widget> _slivers() {
    final top = widget.room.top;
    return [
      for (final chapter in _above.reversed) ...[
        _gap(top),
        _before(chapter, chapter.layout.geometry.count),
        _end(chapter.section),
      ],
      _gap(top),
      _before(_first, _origin),
      SliverList.builder(
        key: _center,
        itemBuilder: (_, i) => _tile(_first, _origin + i),
      ),
      _end(_first.section),
      for (final chapter in _below) ...[
        _gap(top),
        SliverList.builder(
          key: ValueKey(('after', chapter.section)),
          itemBuilder: (_, i) => _tile(chapter, i),
        ),
        _end(chapter.section),
      ],
      _gap(widget.room.clear),
    ];
  }

  @override
  Widget build(
    BuildContext context,
  ) => NotificationListener<ScrollNotification>(
    onNotification: (n) {
      if (n.depth == 0 && n is ScrollUpdateNotification && _scroll.hasClients) {
        _frames.moved(PageTurn.scroll);
        _queue(
          user:
              _scroll.position.userScrollDirection != ScrollDirection.idle ||
              n.dragDetails != null,
        );
      }
      return false;
    },
    child: LayoutBuilder(
      builder: (context, box) => CustomScrollView(
        key: ValueKey(_center),
        clipBehavior: Clip.none,
        primary: false,
        physics: _BookPhysics(() => startsBook),
        controller: _scroll,
        center: _center,
        anchor: widget.room.top / box.maxHeight,
        slivers: _slivers(),
      ),
    ),
  );
}

class _BookPhysics extends ScrollPhysics {
  const _BookPhysics(this.startsBook, {super.parent});
  final bool Function() startsBook;

  @override
  _BookPhysics applyTo(ScrollPhysics? ancestor) =>
      _BookPhysics(startsBook, parent: buildParent(ancestor));

  @override
  bool shouldAcceptUserOffset(ScrollMetrics position) =>
      !startsBook() || super.shouldAcceptUserOffset(position);
}

class _Part extends StatefulWidget {
  const _Part(this.section, this.part, this.shown, {required this.child});
  final int section;
  final ChapterPart part;
  final Set<_PartState> shown;
  final Widget child;
  double get height => part.lead + part.height;

  @override
  State<_Part> createState() => _PartState();
}

class _PartState extends State<_Part> {
  @override
  void initState() {
    super.initState();
    widget.shown.add(this);
  }

  @override
  void dispose() {
    widget.shown.remove(this);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
