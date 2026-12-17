import 'ui/access_scope.dart';
export 'ui/access_scope.dart';
import 'ui/wp_glyph.dart';
import 'ui/cover_light.dart';
import 'catalog/typeset_jacket.dart';
import 'dart:ui' as ui;
import 'package:flutter/material.dart';
import 'books.dart';
import 'presets.dart';

import 'ui/tones.dart';
export 'ui/tones.dart';

const curve = Curves.easeOutCubic;
Duration motion(BuildContext c, int ms) => MediaQuery.disableAnimationsOf(c)
    ? Duration.zero
    : Duration(milliseconds: ms);

TextStyle type(
  double size, {
  bool book = false,
  bool bold = false,
  double tracking = 0,
  FontWeight? weight,
  Color color = white,
  double height = 1.26,
}) => TextStyle(
  fontFamily: book ? 'Newsreader' : 'Inter',
  color: color,
  fontSize: size,
  height: height,
  letterSpacing: tracking,
  fontWeight: weight ?? (bold ? FontWeight.w600 : FontWeight.w400),
  fontVariations: [
    ui.FontVariation('wght', weight?.value.toDouble() ?? (bold ? 600 : 400)),
  ],
);
Widget text(
  String title,
  double size, {
  bool book = false,
  bool bold = false,
  double tracking = 0,
  FontWeight? weight,
  Color color = white,
  double height = 1.26,
  int? lines,
  TextAlign? align,
}) => Builder(
  builder: (context) => Text(
    title,
    style: type(
      size,
      book: book,
      bold: bold || MediaQuery.maybeOf(context)?.boldText == true,
      color: Tones.of(context).resolve(color),
      height: height,
      tracking: tracking,
      weight: MediaQuery.maybeOf(context)?.boldText == true ? null : weight,
    ),
    maxLines: lines,
    textAlign: align,
    overflow: lines == null ? null : TextOverflow.ellipsis,
  ),
);
Widget gap(double n) => SizedBox(width: n, height: n);
BoxDecoration pane({double radius = 100, Color fill = glass, Color? line}) =>
    BoxDecoration(
      color: fill,
      borderRadius: BorderRadius.circular(radius),
      border: line == null ? null : Border.all(color: line),
    );
Widget between(List<Widget> children) =>
    Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: children);

// The frozen review uses a shaded surface on compact displays and
// the dark fallback of wpGlass on split layouts.
BoxDecoration controlSurface(bool split) => split
    ? pane(fill: const Color(0xdb0a0a0b), line: const Color(0x14ffffff))
    : BoxDecoration(
        borderRadius: BorderRadius.circular(100),
        gradient: const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [Color(0xff29292b), Color(0xff1c1c1e), Color(0xff29292b)],
        ),
        border: Border.all(color: const Color(0x18ffffff)),
      );

class Press extends StatefulWidget {
  const Press(
    this.name,
    this.run,
    this.child, {
    super.key,
    this.first = false,
    this.radius = 100,
    this.focusNode,
    this.solidFocus = false,
    this.grow = true,
  });
  final String name;
  final Widget child;
  final VoidCallback run;
  final FocusNode? focusNode;
  final bool solidFocus;
  final bool grow;
  final double radius;
  final bool first;
  @override
  State<Press> createState() => _PressState();
}

class _PressState extends State<Press> {
  bool focus = false, over = false, down = false;
  bool _focused = false;
  Object? _activate(Intent _) {
    widget.run();
    return null;
  }

  @override
  Widget build(BuildContext context) {
    final tv = MediaQuery.sizeOf(context).width >= 1800;
    return Semantics(
      button: true,
      label: widget.name,
      excludeSemantics: true,
      onTap: widget.run,
      child: FocusableActionDetector(
        focusNode: widget.focusNode,
        autofocus: widget.first,
        mouseCursor: SystemMouseCursors.click,
        onShowFocusHighlight: (v) {
          if (!tv) setState(() => focus = v);
        },
        onFocusChange: (v) {
          if (tv && mounted) setState(() => focus = v);
          _focused = v;
          if (v) {
            // TV autofocus can arrive before the incoming route has a size.
            WidgetsBinding.instance.addPostFrameCallback((_) {
              if (!mounted || !_focused) return;
              final target = context.findRenderObject();
              if (target is! RenderBox || !target.attached || !target.hasSize) {
                return;
              }
              Scrollable.ensureVisible(
                context,
                alignmentPolicy: ScrollPositionAlignmentPolicy.keepVisibleAtEnd,
                duration: motion(context, 170),
              );
            });
            WidgetsBinding.instance.ensureVisualUpdate();
          }
        },
        onShowHoverHighlight: (v) => setState(() => over = v),
        actions: {
          // Flutter web maps Enter to ButtonActivateIntent and Space to
          // ActivateIntent. Both should act on the focused control once.
          ActivateIntent: CallbackAction<ActivateIntent>(onInvoke: _activate),
          ButtonActivateIntent: CallbackAction<ButtonActivateIntent>(
            onInvoke: _activate,
          ),
        },
        child: GestureDetector(
          onTap: widget.run,
          behavior: HitTestBehavior.opaque,
          onTapDown: (_) => setState(() => down = true),
          onTapCancel: () => setState(() => down = false),
          onTapUp: (_) => setState(() => down = false),
          child: AnimatedScale(
            scale: down
                ? 0.96
                : focus && tv && widget.grow
                ? 1.055
                : over && widget.grow
                ? 1.025
                : 1,
            curve: curve,
            duration: motion(context, 140),
            child: DecoratedBox(
              position: DecorationPosition.foreground,
              decoration: BoxDecoration(
                color: over ? const Color(0x11ffffff) : null,
                borderRadius: BorderRadius.circular(widget.radius),
                border:
                    focus &&
                        (!widget.solidFocus ||
                            AccessScope.of(context)?.boldRing == true)
                    ? Border.all(
                        color: Tones.of(context).accent,
                        width: AccessScope.of(context)?.boldRing == true
                            ? (tv ? 5 : 4)
                            : tv && widget.grow
                            ? 4
                            : 2,
                      )
                    : null,
              ),
              child: widget.child,
            ),
          ),
        ),
      ),
    );
  }
}

Widget action(
  String name,
  IconData? icon,
  VoidCallback run, {
  String? caption,
  bool primary = false,
  bool only = false,
  bool flat = false,
  bool first = false,
  bool tv = false,
  double? size,
  Color? tint,
  bool arrow = false,
  FocusNode? focusNode,
  BoxDecoration? surface,
}) {
  final h = size ?? (tv ? 66 : 46);
  final ink = tint ?? (primary ? base : white);
  return Press(
    name,
    run,
    Builder(
      builder: (c) {
        final tones = Tones.of(c);
        return Container(
          height: h,
          width: only ? h : null,
          padding: EdgeInsets.symmetric(
            horizontal: only
                ? 0
                : flat
                ? 7
                : tv
                ? 26
                : 16,
          ),
          decoration: flat
              ? null
              : (AccessScope.opaque(c) ? null : surface) ??
                    pane(
                      fill: primary ? tones.ink : tones.surface(c),
                      line: tones.ink.withValues(alpha: .095),
                    ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              if (icon != null)
                WpGlyph(
                  icon,
                  color: tones.resolve(ink),
                  size: only
                      ? h * (icon == Icons.play_arrow_rounded ? .48 : .50)
                      : tv
                      ? 28
                      : 20,
                ),
              if (!only) ...[
                if (icon != null) gap(8),
                Flexible(
                  child: FittedBox(
                    fit: BoxFit.scaleDown,
                    child: text(
                      caption ?? name,
                      tv ? 25 : 16,
                      color: ink,
                      weight: FontWeight.w500,
                    ),
                  ),
                ),
                if (arrow)
                  WpGlyph(
                    Icons.keyboard_arrow_down_rounded,
                    color: tones.resolve(ink),
                    size: 18,
                  ),
              ],
            ],
          ),
        );
      },
    ),
    focusNode: focusNode,
    first: first,
  );
}

Widget circle(
  String name,
  IconData icon,
  VoidCallback run, {
  bool primary = false,
  bool flat = false,
  double size = 44,
  bool first = false,
  Color? tint,
  BoxDecoration? surface,
}) => action(
  name,
  icon,
  run,
  primary: primary,
  flat: flat,
  only: true,
  size: size,
  first: first,
  tint: tint,
  surface: surface,
);

Future<void> sheet(BuildContext context, String title, Widget child) {
  final tv = MediaQuery.sizeOf(context).width >= 1800;
  return showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    showDragHandle: true,
    backgroundColor: Tones.of(context).raised,
    constraints: BoxConstraints(maxWidth: tv ? 860 : 570),
    sheetAnimationStyle: MediaQuery.disableAnimationsOf(context)
        ? AnimationStyle.noAnimation
        : null,
    builder: (c) => SafeArea(
      child: SingleChildScrollView(
        padding: EdgeInsets.fromLTRB(
          22,
          0,
          22,
          36 + MediaQuery.viewInsetsOf(c).bottom,
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            between([
              Flexible(child: text(title, tv ? 34 : 22, bold: true)),
              circle('Close', Icons.close, () => Navigator.pop(c)),
            ]),
            gap(16),
            child,
          ],
        ),
      ),
    ),
  );
}

Widget option(
  BuildContext c,
  String name,
  IconData icon,
  VoidCallback run, {
  bool selected = false,
}) {
  final tv = MediaQuery.sizeOf(c).width >= 1800;
  return Press(
    name,
    () {
      Navigator.pop(c);
      run();
    },
    Container(
      height: tv ? 90 : 58,
      padding: const EdgeInsets.symmetric(horizontal: 14),
      decoration: pane(radius: 14, fill: selected ? glass : Colors.transparent),
      child: Row(
        children: [
          WpGlyph(icon, size: tv ? 34 : 22, color: selected ? gold : muted),
          gap(14),
          Expanded(child: text(name, tv ? 28 : 17, lines: 1)),
          if (selected) const WpGlyph(Icons.check, color: gold),
        ],
      ),
    ),
    radius: 14,
  );
}

class Jacket extends StatelessWidget {
  const Jacket(
    this.id,
    this.width, {
    super.key,
    this.height,
    this.light = false,
    this.audio = false,
  });
  final int id;
  final double width;
  final double? height;
  final bool light, audio;
  @override
  Widget build(BuildContext context) {
    final radius = BorderRadius.circular(light ? 0 : width / 22);
    final slot = audio ? id : (id - 1) % 6;
    final image = Image.asset(
      coverAsset(id, audio),
      fit: light || id != 0 ? BoxFit.fill : BoxFit.cover,
      excludeFromSemantics: true,
    );
    return Semantics(
      label: books[id].title,
      image: true,
      child: Container(
        width: width,
        height: height ?? width / (id == 0 ? 0.71 : .68),
        decoration: BoxDecoration(
          borderRadius: radius,
          boxShadow: light
              ? null
              : [
                  BoxShadow(
                    color: Colors.black54,
                    blurRadius: width * .12,
                    offset: Offset(0, width * .04),
                  ),
                ],
        ),
        child: ClipRRect(
          borderRadius: radius,
          child: Stack(
            fit: StackFit.expand,
            children: [
              if (!audio && id == 0)
                image
              else if (id >= 13)
                TypesetJacket(id, width, artOnly: light)
              else
                Transform.scale(
                  scale: 1.012,
                  child: FractionallySizedBox(
                    widthFactor: 3,
                    heightFactor: 2,
                    alignment: Alignment((slot % 3) - 1, (slot ~/ 3) * 2 - 1),
                    child: image,
                  ),
                ),
              if (!light)
                DecoratedBox(
                  decoration: BoxDecoration(
                    borderRadius: radius,
                    border: Border.all(color: const Color(0x2bffffff)),
                    gradient: const LinearGradient(
                      colors: [
                        Colors.black45,
                        Colors.white24,
                        Colors.black38,
                        Colors.transparent,
                      ],
                      stops: [0, .02, .045, .07],
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

// Blur a small rendering of the selected jacket. Never blur the editor or a screen capture.
class Light extends StatelessWidget {
  const Light(this.id, {super.key, this.audio = false, this.dim = 0});
  final int id;
  final double dim;
  final bool audio;
  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: RepaintBoundary(
      child: LayoutBuilder(
        builder: (context, b) => CoverLight(id, audio, b.biggest, dim),
      ),
    ),
  );
}

typedef Open = void Function(Scene);

class DisclosureLabel extends StatelessWidget {
  const DisclosureLabel(
    this.name,
    this.size, {
    super.key,
    this.color = white,
    this.leading = false,
  });
  final String name;
  final double size;
  final Color color;
  final bool leading;
  @override
  Widget build(BuildContext context) {
    final icon = WpGlyph(
      Icons.expand_more_rounded,
      color: color,
      size: size * 1.14,
    );
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (leading) ...[icon, gap(6)],
        Flexible(
          child: text(name, size, book: leading, color: color, lines: 1),
        ),
        if (!leading) ...[gap(5), icon],
      ],
    );
  }
}
