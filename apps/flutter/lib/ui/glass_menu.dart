import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'access_scope.dart';
import 'adaptive.dart';
import 'closes_with_language.dart';
import 'glass_surface.dart';
import 'growing_menu.dart';
import 'hold_slide.dart';
import 'menu_item.dart';
import 'menu_look.dart';
import 'menu_placement.dart';
import 'menu_pull.dart';
import 'menu_rows.dart';
import 'menu_source.dart';
import 'motion.dart';
import 'press.dart';
import 'submenu.dart';
import 'tokens.dart';
import 'tones.dart';
import 'typography.dart';
import 'wp_glyph.dart';

export 'menu_item.dart';

Future<T?> showGlassMenu<T>(
  BuildContext context, {
  required String dismiss,
  required List<GlassMenuItem<T>?> items,
  AlignmentDirectional origin = AlignmentDirectional.topEnd,
  double width = 286,
  String? heading,
  List<GlassMenuItem<T>> top = const [],
  bool beside = false,
}) {
  return showGlassPopover<T>(
    context,
    dismiss: dismiss,
    origin: origin,
    beside: beside,
    width: displayOf(context).mobile ? MenuLook.widthOf(context) : width,
    builder: (_) => ClosesWithLanguage(
      GlassMenuChoices(
        items,
        origin: origin,
        heading: heading,
        top: top,
        atChosen: beside,
      ),
    ),
  );
}

class GlassMenuChoices<T> extends StatefulWidget {
  const GlassMenuChoices(
    this.items, {
    this.origin = AlignmentDirectional.topEnd,
    this.heading,
    this.choose,
    this.top = const [],
    this.atChosen = false,
    super.key,
  });
  final bool atChosen;
  final ValueChanged<T>? choose;
  final List<GlassMenuItem<T>?> items;
  final List<GlassMenuItem<T>> top;
  final AlignmentDirectional origin;
  final String? heading;
  @override
  State<GlassMenuChoices<T>> createState() => _ChoicesState<T>();
}

class _ChoicesState<T> extends State<GlassMenuChoices<T>>
    with
        TickerProviderStateMixin,
        OpensSubmenu<GlassMenuChoices<T>, GlassMenuItem<T>> {
  final parents = <GlassMenuItem<T>>[];
  void back() {
    parents.last.onExit?.call();
    setState(parents.removeLast);
  }

  void pick(GlassMenuItem<T> item) {
    if (item.submenu != null) {
      item.onEnter?.call();
      setState(() => parents.add(item));
    } else if (widget.choose case final choose?) {
      choose(item.value as T);
    } else {
      Navigator.pop(context, item.value);
    }
  }

  @override
  Widget build(BuildContext context) {
    if (displayOf(context).mobile) return phone(context);
    final current = parents.lastOrNull;
    return moving(context, wide(context, current), current);
  }

  void goBack() {
    inside?.onExit?.call();
    leave();
  }

  void goOut() {
    if (ModalRoute.isCurrentOf(context) != true) return;
    inside?.onExit?.call();
    Navigator.pop(context);
  }

  Widget phone(BuildContext context) {
    final rows = MenuRows(
      widget.items,
      top: widget.top,
      heading: widget.heading,
      atChosen: widget.atChosen,
      choose: pick,
      enter: (item, row) {
        item.onEnter?.call();
        enter(item, row);
      },
    );
    if (!widget.items.any((item) => item?.submenu != null)) return rows;
    return PopScope<Object?>(
      canPop: !within,
      onPopInvokedWithResult: (popped, _) {
        if (!popped && mounted && within) goBack();
      },
      child: withSubmenu(
        rows,
        back: goBack,
        out: goOut,
        rows: (_) {
          final current = widget.items.nonNulls.firstWhere(
            (item) => item.label == inside?.label,
            orElse: () => inside!,
          );
          return MenuRows(
            current.submenu!,
            inside: current,
            turned: step,
            back: goBack,
            choose: pick,
          );
        },
      ),
    );
  }

  Widget wide(BuildContext context, GlassMenuItem<T>? current) {
    final tv = televisionOf(context);
    final tick = tv ? 28.0 : 19.0;
    final corner = tv
        ? CouchMenuShape.row
        : onPhone(context, UiCorner.cell, 15.0);
    final warning = Theme.of(context).colorScheme.error;
    final items = current?.submenu ?? widget.items;
    final all = items.whereType<GlassMenuItem<T>>();
    final chosen = widget.atChosen
        ? all.where((item) => item.checked == true).firstOrNull
        : null;
    final initial = tv ? chosen ?? all.firstOrNull : null;
    return IconTheme.merge(
      data: IconThemeData(color: Tones.of(context).ink),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (current != null)
            Press(
              MaterialLocalizations.of(context).backButtonTooltip,
              back,
              ConstrainedBox(
                constraints: BoxConstraints(minHeight: tv ? 74 : 48),
                child: Padding(
                  padding: EdgeInsets.symmetric(horizontal: tv ? 22 : 0),
                  child: Row(
                    spacing: tv ? 18 : 10,
                    children: [
                      WpGlyph(Icons.chevron_left, size: tv ? 30 : 21),
                      Expanded(
                        child: text(current.label, tv ? 26 : 17, bold: true),
                      ),
                    ],
                  ),
                ),
              ),
              grow: !tv,
              radius: tv ? corner : 100,
            )
          else if (widget.heading case final title?)
            Padding(
              padding: EdgeInsets.fromLTRB(
                tv ? 22 : 12,
                tv ? 12 : 8,
                tv ? 22 : 12,
                tv ? 14 : 4,
              ),
              child: Align(
                alignment: AlignmentDirectional.centerStart,
                child: text(
                  title,
                  tv ? 24 : 14,
                  weight: FontWeight.w600,
                  color: GlassSurface.quiet(context, muted),
                  phone: PhoneText.second,
                ),
              ),
            ),
          ?current?.body,
          for (final item in items)
            if (item == null)
              Divider(
                indent: 8,
                endIndent: 8,
                height: 13,
                color: Tones.of(context).ink.withValues(alpha: .16),
              )
            else
              Semantics(
                checked: item.checked,
                child: Press(
                  item.label,
                  () => pick(item),
                  Container(
                    constraints: BoxConstraints(minHeight: tv ? 74 : 48),
                    padding: EdgeInsets.symmetric(
                      horizontal: tv ? 22 : 12,
                      vertical: 8,
                    ),
                    child: Row(
                      spacing: tv ? 18 : 12,
                      children: [
                        if (item.icon case final icon?)
                          WpGlyph(
                            icon,
                            size: tv ? 30 : 20,
                            color: item.destructive ? warning : null,
                          )
                        else if (item.checked != null)
                          SizedBox.square(
                            dimension: tick,
                            child: item.checked!
                                ? WpGlyph(Icons.check, size: tick)
                                : null,
                          ),
                        Expanded(
                          child: text(
                            item.label,
                            tv ? 26 : 17,
                            tracking: -.25,
                            color: item.destructive ? warning : white,
                          ),
                        ),
                        if (item.detail case final value?)
                          text(
                            value,
                            tv ? 23 : 15,
                            color: GlassSurface.quiet(context, muted),
                          ),
                        if (item.submenu != null)
                          WpGlyph(
                            Icons.chevron_right,
                            size: tv ? 26 : 17,
                            color: GlassSurface.quiet(
                              context,
                              Tones.of(context).secondary,
                            ),
                          ),
                        if (item.icon != null && item.checked == true)
                          WpGlyph(Icons.check, size: tick),
                      ],
                    ),
                  ),
                  first: item == initial,
                  grow: !tv,
                  radius: corner,
                ),
              ),
        ],
      ),
    );
  }

  Widget moving(
    BuildContext context,
    Widget content,
    GlassMenuItem<T>? current,
  ) {
    if (!widget.items.any((item) => item?.submenu != null)) return content;
    return PopScope<Object?>(
      canPop: current == null,
      onPopInvokedWithResult: (popped, _) {
        if (!popped && mounted && parents.isNotEmpty) {
          back();
        }
      },
      child: MediaQuery.disableAnimationsOf(context)
          ? content
          : AnimatedSize(
              duration: motion(context, 240),
              alignment: widget.origin,
              curve: curve,
              child: TweenAnimationBuilder<double>(
                key: ValueKey(current),
                tween: Tween(begin: current == null ? 1 : 0, end: 1),
                duration: motion(context, 180),
                builder: (_, value, child) =>
                    Opacity(opacity: value, child: child),
                child: content,
              ),
            ),
    );
  }
}

Future<T?> showGlassPopover<T>(
  BuildContext context, {
  required String dismiss,
  required AlignmentDirectional origin,
  required double width,
  required WidgetBuilder builder,
  Rect? fallbackAnchor,
  double horizontalMargin = 0,
  bool scrolls = true,
  bool beside = false,
  Listenable? leaving,
}) {
  final anchor = context.findRenderObject()! as RenderBox;
  final navigator = Navigator.of(context);
  final overlay = navigator.overlay!.context.findRenderObject()! as RenderBox;
  final tones = Tones.of(context);
  final phone = displayOf(context).mobile;
  final source = phone && fallbackAnchor == null
      ? MenuSource.of(context)
      : null;
  final trigger =
      fallbackAnchor ??
      source?.placeIn(overlay) ??
      MatrixUtils.transformRect(
        anchor.getTransformTo(overlay),
        Offset.zero & anchor.size,
      );
  final viewport = overlay.size;
  return openMenu<T>(
    context,
    dismiss: dismiss,
    grows: true,
    source: source,
    leaving: leaving,
    barrier: phone
        ? Colors.transparent
        : AccessScope.opaque(context)
        ? Colors.black54
        : origin.y > 0
        ? Colors.black12
        : Colors.black26,
    page: (context, animation, _) => ToneScope(
      tones,
      child: LayoutBuilder(
        builder: (c, box) {
          final target =
              fallbackAnchor == null &&
                  box.biggest != viewport &&
                  anchor.attached &&
                  anchor.hasSize &&
                  overlay.attached
              ? source?.placeIn(overlay) ??
                    MatrixUtils.transformRect(
                      anchor.getTransformTo(overlay),
                      Offset.zero & anchor.size,
                    )
              : trigger;
          return Stack(
            fit: StackFit.expand,
            children: [
              GestureDetector(
                behavior: HitTestBehavior.opaque,
                excludeFromSemantics: true,
                onTap: () {
                  if (ModalRoute.isCurrentOf(c) == true) Navigator.pop(c);
                },
              ),
              GlassMenuPanel(
                target,
                origin,
                math.min(
                  width,
                  math.max(0.0, box.maxWidth - 2 * horizontalMargin),
                ),
                animation,
                builder,
                source: source,
                scrolls: scrolls,
                beside: beside,
              ),
            ],
          );
        },
      ),
    ),
  );
}

abstract final class CouchMenuShape {
  static const panel = 44.0, inset = 14.0, row = 32.0;
}

class GlassMenuPanel extends StatefulWidget {
  const GlassMenuPanel(
    this.trigger,
    this.origin,
    this.width,
    this.animation,
    this.builder, {
    this.source,
    this.scrolls = true,
    this.beside = false,
    super.key,
  });
  final MenuSource? source;
  final bool scrolls, beside;
  final Animation<double> animation;
  final WidgetBuilder builder;
  final Rect trigger;
  final AlignmentDirectional origin;
  final double width;
  @override
  State<GlassMenuPanel> createState() => _PanelState();
}

class _PanelState extends State<GlassMenuPanel> {
  CurvedAnimation timing() => CurvedAnimation(
    parent: widget.animation,
    curve: Curves.linear,
    reverseCurve: Curves.easeInCubic,
  );

  late CurvedAnimation animation = timing();
  final start = MenuStart();

  @override
  void didUpdateWidget(GlassMenuPanel oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.animation != widget.animation) {
      animation.dispose();
      animation = timing();
    }
  }

  @override
  void dispose() {
    animation.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final padding = MediaQuery.viewPaddingOf(context);
    final safe = MediaQuery.paddingOf(context);
    final keyboard = MediaQuery.viewInsetsOf(context).bottom;
    final edge = EdgeInsets.fromLTRB(
      math.max(14, math.max(padding.left, safe.left)),
      math.max(8, math.max(padding.top, safe.top)),
      math.max(14, math.max(padding.right, safe.right)),
      math.max(12, math.max(keyboard, math.max(padding.bottom, safe.bottom))),
    );
    final phone = displayOf(context).mobile;
    final choices = Material(
      type: MaterialType.transparency,
      child: widget.scrolls
          ? SingleChildScrollView(
              primary: true,
              physics: const ClampingScrollPhysics(),
              padding: EdgeInsets.all(
                phone
                    ? MenuLook.inset
                    : televisionOf(context)
                    ? CouchMenuShape.inset
                    : 8,
              ),
              child: MenuContent(child: Builder(builder: widget.builder)),
            )
          : MenuContent(child: Builder(builder: widget.builder)),
    );
    return CustomSingleChildLayout(
      delegate: MenuPlacement(
        trigger: widget.trigger,
        direction: widget.origin.resolve(Directionality.of(context)),
        insets: edge,
        width: widget.width,
        progress: phone ? null : animation,
        start: start,
        covers: widget.source != null,
        beside: widget.beside,
      ),
      child: phone
          ? SlideArea(
              child: GrowingMenu(
                widget.animation,
                start,
                source: widget.source,
                child: choices,
              ),
            )
          : GlassMenuReveal(animation, child: choices),
    );
  }
}

class GlassMenuReveal extends StatelessWidget {
  const GlassMenuReveal(this.animation, {required this.child, super.key});
  final Animation<double> animation;
  final Widget child;
  @override
  Widget build(BuildContext context) {
    return MenuPull(
      child: AnimatedBuilder(
        animation: animation,
        child: FadeTransition(
          opacity: animation.drive(
            CurveTween(curve: const Interval(.16, .74, curve: Curves.easeOut)),
          ),
          child: child,
        ),
        builder: (_, body) {
          final p = curve.transform(animation.value);
          return Transform.scale(
            scaleX: .15 + .85 * p,
            scaleY: .10 + .9 * p,
            child: GlassSurface(
              radius:
                  (televisionOf(context)
                      ? CouchMenuShape.panel
                      : UiCorner.menu) +
                  72 * (1 - p) * (1 - p),
              overArtwork: true,
              child: body!,
            ),
          );
        },
      ),
    );
  }
}
