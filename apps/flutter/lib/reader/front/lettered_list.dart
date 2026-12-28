import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/faded_glass.dart';
import '../../ui/follow_focused.dart';
import '../../ui/scroll_value.dart';
import '../../ui/text_ruler.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../wide/column.dart';
import '../wide/parts.dart';
import 'covers_once_still.dart';
import 'letter_rail.dart';
import 'parts.dart';

class LetteredRow<T> {
  const LetteredRow(this.letter, this.item);
  final String? letter;
  final T item;
}

class LetteredList<T> extends StatefulWidget {
  const LetteredList({
    required this.heading,
    required this.lead,
    required this.rows,
    required this.id,
    required this.row,
    required this.extent,
    super.key,
  });
  final Widget heading;
  final List<Widget> lead;
  final List<LetteredRow<T>> rows;
  final Object Function(T item) id;
  final Widget Function(T item, {required bool last}) row;
  final double Function(TextRuler ruler, T item, double width) extent;

  static const enough = 20, abreast = 460.0;

  @override
  State<LetteredList<T>> createState() => _LetteredListState<T>();
}

class _LetteredListState<T> extends State<LetteredList<T>> {
  final _scroll = ScrollController(), _sliver = GlobalKey();
  final _starts = <String, int>{};
  final _places = <Key, int>{};
  final _paired = <Object, GlobalKey>{};
  List<(String?, List<T>)> _entries = const [];
  int _across = 1;
  List<double> _extents = const [];
  Object? _measured;

  bool get _lettered =>
      widget.rows.length >= LetteredList.enough &&
      widget.rows.first.letter != null;

  void _measure(BuildContext context) {
    final look = (
      widget.rows,
      MediaQuery.sizeOf(context).width,
      MediaQuery.textScalerOf(context),
      MediaQuery.boldTextOf(context),
    );
    if (look == _measured) return;
    _measured = look;
    _starts.clear();
    _places.clear();
    final ruler = TextRuler(context);
    final entries = <(String?, List<T>)>[], extents = <double>[];
    final header = _Letter.extent(ruler);
    final whole = MediaQuery.sizeOf(context).width;
    final large = ruler.scaler.scale(17) / 17;
    _across =
        displayOf(context).abreast && whole >= 2 * LetteredList.abreast * large
        ? 2
        : 1;
    final width = whole / _across;
    String? at;
    for (final row in widget.rows) {
      if (_lettered && row.letter != at) {
        at = row.letter;
        _starts.putIfAbsent(at!, () => entries.length);
        _places[_letterKey(at)] = entries.length;
        entries.add((at, const []));
        extents.add(header);
      }
      final extent = widget.extent(ruler, row.item, width);
      final open = entries.lastOrNull;
      if (open != null && open.$1 == null && open.$2.length < _across) {
        open.$2.add(row.item);
        extents.last = math.max(extents.last, extent);
      } else {
        entries.add((null, [row.item]));
        extents.add(extent);
      }
      _places[_keyOf(row.item)] = entries.length - 1;
    }
    ruler.dispose();
    _entries = entries;
    _extents = extents;
  }

  static Key _letterKey(String letter) => ValueKey(('letter', letter));

  Key _keyOf(T item) {
    final id = widget.id(item);
    return _across == 1 ? ValueKey(id) : _paired[id] ??= GlobalKey();
  }

  double _startIn(List<double> extents, int index) =>
      extents.take(index).fold(0, (all, one) => all + one);

  @override
  void didUpdateWidget(LetteredList<T> old) {
    super.didUpdateWidget(old);
    if (_measured == null || identical(widget.rows, old.rows)) return;
    final before = _extents;
    _measure(context);
    followFocused(
      context,
      (key) => _places[key],
      (i) => _startIn(_extents, i),
      startedAt: (i) => _startIn(before, i),
    );
  }

  void _jump(String letter) {
    final sliver = _sliver.currentContext?.findRenderObject();
    if (sliver is! RenderSliver || _starts.isEmpty) return;
    final from = railLetters.indexOf(letter);
    final present = railLetters.where(_starts.containsKey);
    if (present.isEmpty) return;
    final target = present.firstWhere(
      (one) => railLetters.indexOf(one) >= from,
      orElse: () => present.last,
    );
    final offset =
        sliver.constraints.precedingScrollExtent +
        _startIn(_extents, _starts[target]!);
    final top = PhoneChrome.statusOf(context) + 46;
    final position = _scroll.position;
    _scroll.jumpTo((offset - top).clamp(0.0, position.maxScrollExtent));
  }

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  bool _last(int index) =>
      index + 1 == _entries.length || _entries[index + 1].$1 != null;

  Widget _line(BuildContext context, int index) {
    final items = _entries[index].$2, last = _last(index);
    if (_across == 1) {
      return PassingRow(
        widget.row(items.single, last: last),
        key: _keyOf(items.single),
      );
    }
    return Row(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (var i = 0; i < _across; i++)
          Expanded(
            child: i < items.length
                ? Measured(
                    PassingRow(
                      widget.row(items[i], last: last),
                      key: _keyOf(items[i]),
                    ),
                  )
                : const SizedBox.shrink(),
          ),
      ],
    );
  }

  List<Widget> _slivers(BuildContext context, double status) => [
    SliverToBoxAdapter(
      child: Padding(
        padding: EdgeInsets.only(top: status),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: widget.lead,
        ),
      ),
    ),
    SliverVariedExtentList.builder(
      key: _sliver,
      itemCount: _entries.length,
      itemExtentBuilder: (index, _) =>
          index < _extents.length ? _extents[index] : null,
      findChildIndexCallback: (key) => _places[key],
      itemBuilder: (context, index) =>
          switch (_entries.elementAtOrNull(index)) {
            (final letter?, _) => _Letter(letter, key: _letterKey(letter)),
            (_, _) => _line(context, index),
            null => null,
          },
    ),
    SliverToBoxAdapter(
      child: SizedBox(height: PhoneChrome.clearanceOf(context) + 24),
    ),
  ];

  @override
  Widget build(BuildContext context) => Stack(
    children: [
      ReachTop(
        heading: widget.heading,
        (context, status) => CustomScrollView(
          controller: _scroll,
          clipBehavior: Clip.none,
          slivers: WideColumn.built(context, (context) {
            _measure(context);
            return _slivers(context, status);
          }, most: WideColumn.whole),
        ),
      ),
      if (_lettered)
        Material(
          type: MaterialType.transparency,
          child: Stack(children: [_Rail(_scroll, _sliver, _jump)]),
        ),
    ],
  );
}

class _Rail extends StatelessWidget {
  const _Rail(this.scroll, this.sliver, this.jump);
  final ScrollController scroll;
  final GlobalKey sliver;
  final ValueChanged<String> jump;

  bool _near(BuildContext context) {
    final list = sliver.currentContext?.findRenderObject();
    if (list is! RenderSliver || scroll.positions.length != 1) return false;
    final first = list.constraints.precedingScrollExtent;
    return scroll.offset > 0 &&
        scroll.offset > first - MediaQuery.sizeOf(context).height * .72;
  }

  @override
  Widget build(BuildContext context) {
    const top = 64.0;
    final room =
        MediaQuery.sizeOf(context).height -
        PhoneChrome.statusOf(context) -
        PhoneChrome.clearanceOf(context) -
        top -
        8;
    final step = (room / railLetters.length).clamp(9.0, 15.0);
    final spare = (room - step * railLetters.length).clamp(0.0, 1000.0);
    return PositionedDirectional(
      end: 0,
      top: top + spare / 2,
      child: ScrollValue<bool>(
        source: scroll,
        read: () => _near(context),
        child: LetterRail(jump, step: step),
        builder: (_, here, child) => IgnorePointer(
          ignoring: !here,
          child: ExcludeSemantics(
            excluding: !here,
            child: FadedGlass.towards(
              here ? 1 : 0,
              duration: motion(context, 180),
              child: child!,
            ),
          ),
        ),
      ),
    );
  }
}

class _Letter extends StatelessWidget {
  const _Letter(this.letter, {super.key});
  final String letter;

  static double extent(TextRuler ruler) =>
      20 + ruler.height('A', PhoneText.lead.size, room: 100);

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(UiEdge.page, 18, UiEdge.page, 2),
    child: Semantics(
      header: true,
      child: text(
        letter,
        PhoneText.lead.size,
        weight: FontWeight.w700,
        color: quiet(context),
      ),
    ),
  );
}
