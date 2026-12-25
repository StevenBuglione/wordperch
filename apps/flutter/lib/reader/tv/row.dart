import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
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

class TvRow extends StatelessWidget {
  const TvRow(
    this.groups, {
    required this.at,
    required this.shown,
    required this.point,
    super.key,
  });
  final List<List<TvItem>> groups;
  final int at;
  final bool shown;
  final ValueChanged<int> point;

  @override
  Widget build(BuildContext context) {
    var index = 0;
    final capsules = [
      for (final group in groups)
        GlassSurface(
          overArtwork: true,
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
          opacity: shown ? 1 : 0,
          duration: motion(context, shown ? 180 : 140),
          curve: curve,
          child: MediaQuery.withClampedTextScaling(
            maxScaleFactor: 1.3,
            child: FittedBox(
              fit: BoxFit.scaleDown,
              child: Row(
                mainAxisSize: MainAxisSize.min,
                spacing: 18,
                children: capsules,
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _item(TvItem item, int index) => _TvKey(
    item,
    focused: shown && index == at,
    press: () {
      point(index);
      item.run();
    },
    key: ValueKey(index),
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
    final ink = focused ? Colors.black : white;
    final named = item.spelled || focused;
    final ring =
        focused &&
        (AccessScope.of(context)?.boldRing == true ||
            MediaQuery.highContrastOf(context));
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
        child: AnimatedContainer(
          duration: motion(context, 140),
          curve: curve,
          height: _height,
          constraints: const BoxConstraints(minWidth: _height + 8),
          padding: EdgeInsets.symmetric(horizontal: named ? 24 : 0),
          alignment: Alignment.center,
          foregroundDecoration: ring
              ? const ShapeDecoration(
                  shape: StadiumBorder(side: BorderSide(width: 3)),
                )
              : null,
          decoration: ShapeDecoration(
            shape: ring
                ? const StadiumBorder(
                    side: BorderSide(
                      color: Colors.white,
                      width: 5,
                      strokeAlign: BorderSide.strokeAlignOutside,
                    ),
                  )
                : const StadiumBorder(),
            color: focused
                ? Colors.white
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
                  text(
                    item.name,
                    27,
                    weight: FontWeight.w600,
                    color: ink,
                    lines: 1,
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
