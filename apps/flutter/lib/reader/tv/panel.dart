import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';

const tvPanelWidth = 880.0;

Future<T?> showTvPanel<T>(
  BuildContext context,
  WidgetBuilder builder, {
  bool dims = true,
}) => showGeneralDialog<T>(
  context: context,
  barrierDismissible: true,
  barrierLabel: MaterialLocalizations.of(context).modalBarrierDismissLabel,
  barrierColor: Color(dims ? 0x66000000 : 0x00000000),
  transitionDuration: motion(context, 260),
  pageBuilder: (context, _, _) => ToneScope(
    Tones.dark,
    child: Align(
      alignment: AlignmentDirectional.centerEnd,
      child: Padding(
        padding: const EdgeInsets.all(36),
        child: SizedBox(
          width: tvPanelWidth,
          height: double.infinity,
          child: Material(
            color: const Color(0xff1f1f21),
            clipBehavior: Clip.antiAlias,
            shape: RoundedSuperellipseBorder(
              borderRadius: BorderRadius.circular(44),
              side: const BorderSide(color: Color(0x24ffffff)),
            ),
            child: builder(context),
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

class TvPanel extends StatelessWidget {
  const TvPanel(this.title, this.child, {this.below, super.key});
  final String title;
  final Widget? below;
  final Widget child;

  @override
  Widget build(BuildContext context) => FocusTraversalGroup(
    policy: ReadingOrderTraversalPolicy(),
    child: Column(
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
        Expanded(child: child),
      ],
    ),
  );
}

class TvLine extends StatefulWidget {
  const TvLine(
    this.name, {
    required this.run,
    this.icon,
    this.value,
    this.under,
    this.marked = false,
    this.chosen = false,
    this.first = false,
    this.inset = 0,
    this.serif = false,
    this.lines = 2,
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
  final bool marked, chosen, first, serif;
  final double inset;
  final int lines;
  final VoidCallback? run, less, more, held;
  final FocusNode? node;
  final (bool, bool) ends;

  @override
  State<TvLine> createState() => _TvLineState();
}

class _TvLineState extends State<TvLine> {
  bool _focused = false, _down = false;

  static final _confirm = {
    LogicalKeyboardKey.select,
    LogicalKeyboardKey.enter,
    LogicalKeyboardKey.numpadEnter,
    LogicalKeyboardKey.gameButtonA,
  };

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    final key = event.logicalKey;
    final step = switch (key) {
      LogicalKeyboardKey.arrowLeft => widget.less,
      LogicalKeyboardKey.arrowRight => widget.more,
      _ => null,
    };
    if (step != null) {
      if (event is! KeyUpEvent) step();
      return KeyEventResult.handled;
    }
    if (key == LogicalKeyboardKey.contextMenu && widget.held != null) {
      if (event is KeyDownEvent) widget.held!();
      return KeyEventResult.handled;
    }
    if (!_confirm.contains(key)) return KeyEventResult.ignored;
    if (event is KeyDownEvent) {
      _down = true;
      if (widget.held == null) _run();
    } else if (event is KeyRepeatEvent) {
      if (_down && widget.held != null) {
        _down = false;
        widget.held!();
      }
    } else if (_down && widget.held != null) {
      _run();
    }
    return KeyEventResult.handled;
  }

  void _run() {
    _down = false;
    (widget.run ?? widget.more)?.call();
  }

  void _seen(bool focused) {
    setState(() => _focused = focused);
    _down = false;
    if (focused) {
      Scrollable.ensureVisible(
        context,
        alignment: .5,
        duration: motion(context, 160),
        curve: curve,
      ).ignore();
    }
  }

  @override
  Widget build(BuildContext context) {
    final TvLine(:name, :value, :under, :icon) = widget;
    final ink = _focused ? Colors.black : white;
    final quiet = _focused ? const Color(0xa6000000) : muted;
    final able = widget.run != null || widget.more != null;
    final steps = widget.less != null || widget.more != null;
    final contrast = MediaQuery.highContrastOf(context);
    return Semantics(
      button: true,
      enabled: able,
      selected: widget.marked || widget.chosen,
      label: [name, ?under, if (steps) ?value].join(', '),
      value: steps ? null : value,
      excludeSemantics: true,
      onTap: able ? _run : null,
      onLongPress: widget.held,
      onIncrease: widget.more,
      onDecrease: widget.less,
      child: Focus(
        focusNode: widget.node,
        autofocus: widget.first,
        canRequestFocus: able,
        onFocusChange: _seen,
        onKeyEvent: _key,
        child: GestureDetector(
          onTap: able ? _run : null,
          child: AnimatedContainer(
            duration: motion(context, 110),
            constraints: const BoxConstraints(minHeight: 72),
            margin: const EdgeInsets.symmetric(horizontal: 24, vertical: 3),
            padding: EdgeInsetsDirectional.fromSTEB(
              24 + widget.inset,
              14,
              24,
              14,
            ),
            decoration: ShapeDecoration(
              color: _focused
                  ? Colors.white
                  : widget.marked
                  ? const Color(0x1affffff)
                  : const Color(0x00ffffff),
              shape: RoundedSuperellipseBorder(
                borderRadius: BorderRadius.circular(22),
                side: _focused && contrast
                    ? const BorderSide(width: 4)
                    : BorderSide.none,
              ),
            ),
            child: Row(
              children: [
                if (icon != null) ...[
                  WpGlyph(icon, size: 32, color: ink),
                  gap(20),
                ],
                if (widget.marked) ...[
                  Container(
                    width: 7,
                    height: 34,
                    decoration: BoxDecoration(
                      color: _focused ? const Color(0xffb07b00) : gold,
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
                        book: widget.serif,
                        weight: widget.marked
                            ? FontWeight.w600
                            : FontWeight.w400,
                        lines: widget.lines,
                        color: able ? ink : quiet,
                      ),
                      if (under != null) ...[
                        gap(6),
                        text(under, 24, color: quiet, lines: 1),
                      ],
                    ],
                  ),
                ),
                if (value != null) ...[
                  gap(24),
                  if (steps) _step(!widget.ends.$1, Icons.chevron_left),
                  ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 330),
                    child: text(value, 27, color: quiet, lines: 1),
                  ),
                  if (steps) _step(!widget.ends.$2, Icons.chevron_right),
                ],
                if (widget.chosen) ...[
                  gap(20),
                  WpGlyph(Icons.check, size: 30, color: ink),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _step(bool able, IconData icon) => Opacity(
    opacity: _focused && able ? 1 : 0,
    child: Padding(
      padding: const EdgeInsets.symmetric(horizontal: 4),
      child: WpGlyph(icon, size: 30, color: Colors.black),
    ),
  );
}
