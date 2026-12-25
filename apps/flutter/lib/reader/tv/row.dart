import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/couch/glass.dart';
import '../../ui/couch/standing.dart';
import '../../ui/symbol_view.dart';
import '../../ui/wp_glyph.dart';
import 'pages.dart';

typedef TvItem = ({
  String name,
  IconData? icon,
  WpSymbol? symbol,
  bool chosen,
  bool spelled,
  VoidCallback run,
});

class TvRow extends StatefulWidget {
  const TvRow(
    this.groups, {
    required this.at,
    required this.shown,
    required this.point,
    this.ink = white,
    super.key,
  });
  final List<List<TvItem>> groups;
  final int at;
  final bool shown;
  final ValueChanged<int> point;
  final Color ink;

  @override
  State<TvRow> createState() => _TvRowState();
}

class _TvRowState extends State<TvRow> {
  static const _unseen = .005;
  final _links = <int, LayerLink>{};
  Timer? _drawn;
  bool _ready = false;

  @override
  void initState() {
    super.initState();
    _drawn = Timer(
      const Duration(milliseconds: 600),
      () => setState(() => _ready = true),
    );
  }

  @override
  void dispose() {
    _drawn?.cancel();
    super.dispose();
  }

  List<TvItem> get _items => [for (final group in widget.groups) ...group];

  @override
  Widget build(BuildContext context) {
    var index = 0;
    final shown = widget.shown;
    final capsules = [
      for (final group in widget.groups)
        CouchGlass(
          child: Padding(
            padding: const EdgeInsets.all(6),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              spacing: 4,
              children: [for (final item in group) _item(item, index++)],
            ),
          ),
        ),
    ];
    return ExcludeSemantics(
      excluding: !shown,
      child: IgnorePointer(
        ignoring: !shown,
        child: AnimatedOpacity(
          opacity: shown
              ? 1
              : _ready
              ? 0
              : _unseen,
          duration: motion(context, shown ? 180 : 140),
          curve: curve,
          child: MediaQuery.withClampedTextScaling(
            maxScaleFactor: 1.3,
            child: FittedBox(
              fit: BoxFit.scaleDown,
              child: Stack(
                clipBehavior: Clip.none,
                children: [
                  Row(
                    mainAxisSize: MainAxisSize.min,
                    spacing: 18,
                    children: capsules,
                  ),
                  ?_name(),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget? _name() {
    final items = _items, at = widget.at;
    if (!widget.shown && _ready ||
        at < 0 ||
        at >= items.length ||
        items[at].spelled) {
      return null;
    }
    return Positioned(
      left: 0,
      top: 0,
      child: CompositedTransformFollower(
        link: _link(at),
        targetAnchor: Alignment.topCenter,
        followerAnchor: Alignment.bottomCenter,
        offset: const Offset(0, -6),
        child: ExcludeSemantics(
          child: SizedBox(
            height: TvPages.rowName,
            child: Center(
              widthFactor: 1,
              child: MediaQuery.withNoTextScaling(
                child: text(
                  items[at].name,
                  24,
                  weight: FontWeight.w600,
                  height: 1.1,
                  color: widget.ink,
                  lines: 1,
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  LayerLink _link(int index) => _links[index] ??= LayerLink();

  Widget _item(TvItem item, int index) => CompositedTransformTarget(
    link: _link(index),
    child: _TvKey(
      item,
      focused: (widget.shown || !_ready) && index == widget.at,
      press: () {
        widget.point(index);
        item.run();
      },
      key: ValueKey(index),
    ),
  );
}

class _TvKey extends StatelessWidget {
  const _TvKey(
    this.item, {
    required this.focused,
    required this.press,
    super.key,
  });
  final TvItem item;
  final bool focused;
  final VoidCallback press;

  static const _height = TvPages.rowHeight - 12;

  @override
  Widget build(BuildContext context) {
    final ink = (focused ? Tones.focused : Tones.dark).ink;
    final named = item.spelled;
    final mark = switch (item) {
      (icon: final icon?, symbol: _, name: _, chosen: _, spelled: _, run: _) =>
        WpGlyph(icon, size: 30, color: ink),
      (
        symbol: final symbol?,
        icon: _,
        name: _,
        chosen: _,
        spelled: _,
        run: _,
      ) =>
        SymbolView(symbol, size: 30, color: ink),
      _ => null,
    };
    return Semantics(
      button: true,
      selected: item.chosen,
      focused: focused,
      label: item.name,
      excludeSemantics: true,
      onTap: press,
      child: GestureDetector(
        onTap: press,
        behavior: HitTestBehavior.opaque,
        child: Standing(
          focused,
          child: Stack(
            clipBehavior: Clip.none,
            children: [
              _key(context, ink, mark, named: named),
              if (focused && FocusRing.wanted(context)) const FocusRing(100),
            ],
          ),
        ),
      ),
    );
  }

  Widget _key(
    BuildContext context,
    Color ink,
    Widget? mark, {
    required bool named,
  }) => AnimatedContainer(
    duration: motion(context, 140),
    curve: curve,
    height: _height,
    constraints: const BoxConstraints(minWidth: _height + 8),
    padding: EdgeInsets.symmetric(horizontal: named ? 24 : 0),
    alignment: Alignment.center,
    decoration: ShapeDecoration(
      shape: const StadiumBorder(),
      color: focused
          ? Tones.focused.canvas
          : item.chosen && item.spelled
          ? const Color(0x2effffff)
          : const Color(0x00ffffff),
    ),
    child: AnimatedSize(
      duration: motion(context, 180),
      curve: curve,
      alignment: AlignmentDirectional.centerStart,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: 12,
        children: [
          ?mark,
          if (named)
            text(item.name, 27, weight: FontWeight.w600, color: ink, lines: 1),
        ],
      ),
    ),
  );
}
