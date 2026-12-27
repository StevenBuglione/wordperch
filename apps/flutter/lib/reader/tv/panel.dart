import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/couch/glass.dart';
import '../../ui/couch/standing.dart';
import '../../ui/spoken_barrier.dart';
import '../../ui/wp_glyph.dart';

const tvPanelWidth = 880.0;

Future<T?> showTvPanel<T>(
  BuildContext context,
  WidgetBuilder builder, {
  bool dims = true,
}) {
  final flat = FlatGlass.at(context);
  return showSpokenPanel<T>(
    context: context,
    barrierLabel: MaterialLocalizations.of(context).modalBarrierDismissLabel,
    barrierColor: Color(dims ? 0x66000000 : 0x00000000),
    transitionDuration: motion(context, 260),
    pageBuilder: (context, _, _) => FlatGlass(
      flat,
      child: ToneScope(
        Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.couch,
        child: Align(
          alignment: AlignmentDirectional.topEnd,
          child: Padding(
            padding: const EdgeInsets.all(36),
            child: SizedBox(
              width: tvPanelWidth,
              child: CouchGlass(
                radius: 44,
                child: Material(
                  type: MaterialType.transparency,
                  child: ClipRRect(
                    borderRadius: BorderRadius.circular(44),
                    child: builder(context),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    ),
    transitionBuilder: (context, animation, _, child) {
      final eased = CurvedAnimation(
        parent: animation,
        curve: curve,
        reverseCurve: Curves.easeInCubic,
      );
      final from = Directionality.of(context) == TextDirection.rtl ? -1.0 : 1.0;
      return SlideTransition(
        position: Tween(
          begin: Offset(
            MediaQuery.disableAnimationsOf(context) ? 0 : .5 * from,
            0,
          ),
          end: Offset.zero,
        ).animate(eased),
        child: child,
      );
    },
  );
}

class TvPanel extends StatelessWidget {
  const TvPanel(this.title, this.child, {this.below, super.key});
  final String title;
  final Widget? below;
  final Widget child;

  @override
  Widget build(BuildContext context) => FocusTraversalGroup(
    policy: ReadingOrderTraversalPolicy(),
    child: Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(48, 40, 48, 20),
          child: Semantics(
            header: true,
            child: text(title, 40, bold: true, tracking: -.6, lines: 1),
          ),
        ),
        ?below,
        Flexible(child: child),
      ],
    ),
  );
}

class TvLine extends StatelessWidget {
  const TvLine(
    this.name, {
    required this.run,
    this.icon,
    this.lead,
    this.value,
    this.under,
    this.marked = false,
    this.first = false,
    this.inset = 0,
    this.serif = false,
    this.less,
    this.more,
    this.held,
    this.node,
    this.ends = (false, false),
    super.key,
  });
  final String name;
  final String? value, under;
  final IconData? icon;
  final Widget? lead;
  final bool marked, first, serif;
  final double inset;
  final VoidCallback? run, less, more, held;
  final FocusNode? node;
  final (bool, bool) ends;

  static const _corner = 22.0, _placeOnWhite = Color(0xff9a6b00);

  KeyEventResult _step(FocusNode _, KeyEvent event) {
    final step = switch (event.logicalKey) {
      LogicalKeyboardKey.arrowLeft => less,
      LogicalKeyboardKey.arrowRight => more,
      _ => null,
    };
    if (step == null) return KeyEventResult.ignored;
    if (event is! KeyUpEvent) step();
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 3),
    child: Semantics(
      selected: marked ? true : null,
      onIncrease: more,
      onDecrease: less,
      child: Focus(
        canRequestFocus: false,
        skipTraversal: true,
        onKeyEvent: _step,
        child: Press(
          [name, ?under, ?value].join(', '),
          run ?? more ?? () {},
          Builder(builder: _face),
          first: first,
          focusNode: node,
          onLongPress: held,
          radius: _corner,
          grow: false,
        ),
      ),
    ),
  );

  Widget _face(BuildContext context) {
    final tones = Tones.of(context), focused = Standing.of(context);
    final steps = less != null || more != null;
    final quiet = tones.secondary;
    return Container(
      constraints: const BoxConstraints(minHeight: 72),
      padding: EdgeInsetsDirectional.fromSTEB(24 + inset, 14, 24, 14),
      decoration: ShapeDecoration(
        color: marked && !focused
            ? tones.ink.withValues(alpha: .1)
            : const Color(0x00ffffff),
        shape: RoundedSuperellipseBorder(
          borderRadius: BorderRadius.circular(_corner),
        ),
      ),
      child: Row(
        children: [
          if (lead case final lead?) ...[lead, gap(24)],
          if (icon case final icon?) ...[
            WpGlyph(icon, size: 32, color: tones.ink),
            gap(20),
          ],
          if (marked) ...[
            Container(
              width: 7,
              height: 34,
              decoration: BoxDecoration(
                color: focused ? _placeOnWhite : tones.notice,
                borderRadius: BorderRadius.circular(4),
              ),
            ),
            gap(18),
          ],
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                text(
                  name,
                  29,
                  book: serif,
                  weight: marked ? FontWeight.w600 : FontWeight.w400,
                  lines: 2,
                  color: run == null && !steps ? quiet : tones.ink,
                ),
                if (under case final under?) ...[
                  gap(6),
                  text(under, 24, color: quiet, lines: 1),
                ],
              ],
            ),
          ),
          if (value case final value?) ...[
            gap(24),
            if (steps) _way(tones, Icons.chevron_left, focused && !ends.$1),
            ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 330),
              child: text(value, 27, color: quiet, lines: 1),
            ),
            if (steps) _way(tones, Icons.chevron_right, focused && !ends.$2),
          ],
        ],
      ),
    );
  }

  Widget _way(Tones tones, IconData icon, bool shown) => Opacity(
    opacity: shown ? 1 : 0,
    child: Padding(
      padding: const EdgeInsets.symmetric(horizontal: 4),
      child: WpGlyph(icon, size: 30, color: tones.ink),
    ),
  );
}

class TvHead extends StatelessWidget {
  const TvHead(
    this.name, {
    required this.node,
    required this.shown,
    required this.show,
    super.key,
  });
  final String name;
  final FocusNode node;
  final bool shown;
  final VoidCallback show;

  @override
  Widget build(BuildContext context) => Semantics(
    selected: shown ? true : null,
    child: Press(
      name,
      show,
      Builder(
        builder: (context) => Container(
          height: 60,
          padding: const EdgeInsets.symmetric(horizontal: 26),
          decoration: ShapeDecoration(
            shape: const StadiumBorder(),
            color: shown && !Standing.of(context)
                ? const Color(0x2effffff)
                : const Color(0x00ffffff),
          ),
          child: Center(
            child: text(
              name,
              27,
              weight: FontWeight.w600,
              lines: 1,
              color: Tones.of(context).ink,
            ),
          ),
        ),
      ),
      focusNode: node,
      focusChanged: (focused) {
        if (focused) show();
      },
      grow: false,
    ),
  );
}
